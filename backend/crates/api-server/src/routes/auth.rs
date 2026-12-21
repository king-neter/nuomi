//! 认证与当前会话路由（`/auth/login`、`refresh`、`logout`、`me`、`me/permissions`）。
//! 负责密码校验、失败锁定、JWT 双令牌轮换/撤销与登录审计日志。

use axum::Json;
use axum::extract::State;
use chrono::{DateTime, Utc};
use http::StatusCode;
use nbs_app_core::entities::users;
use nbs_audit::application::AuditService;
use nbs_audit::infrastructure::NewAuditLog;
use nbs_auth::domain::{LockoutPolicy, LoginFailureState, ensure_can_login, record_failed_login};
use nbs_common::{AppError, RequestId};
use nbs_user::application::{UserItemDto, UserService};
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::security::{
    AuthUser, consume_refresh_jti, decode_token, issue_token_pair, load_auth_user_from_db,
    parse_user_status, store_refresh_jti, verify_password,
};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogoutRequest {
    pub refresh_token: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: &'static str,
    pub expires_in: u64,
    pub user: UserItemDto,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionsResponse {
    pub user_id: Uuid,
    pub permission_version: i32,
    pub permissions: Vec<String>,
}

pub async fn login(
    State(state): State<AppState>,
    req_id: RequestId,
    Json(body): Json<LoginRequest>,
) -> Result<Json<TokenResponse>, AppError> {
    let rid = Some(req_id.0.clone());
    let db = state.require_db(rid.clone())?;

    let username = body.username.trim();
    if username.is_empty() || body.password.is_empty() {
        return Err(AppError::BadRequest {
            code: "VALIDATION_ERROR".to_owned(),
            message: "用户名和密码不能为空".to_owned(),
            request_id: rid,
        });
    }

    let user_row = users::Entity::find()
        .filter(users::Column::Username.eq(username))
        .one(db)
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?
        .ok_or_else(|| AppError::Unauthorized {
            message: "账号或密码错误".to_owned(),
            request_id: rid.clone(),
        })?;

    let status = parse_user_status(&user_row.status);
    let now_unix = Utc::now().timestamp();
    ensure_can_login(
        status,
        user_row.locked_until.map(|t| t.timestamp()),
        now_unix,
    )
    .map_err(|err| err.to_app_error(rid.clone()))?;

    let valid_pw = user_row
        .password_hash
        .as_deref()
        .is_some_and(|h| verify_password(&body.password, h));

    if !valid_pw {
        let policy = LockoutPolicy::new(5, 900).map_err(|err| err.to_app_error(rid.clone()))?;
        let next = record_failed_login(
            &LoginFailureState {
                status,
                failed_login_count: user_row.failed_login_count.max(0) as u32,
                locked_until_epoch_secs: user_row.locked_until.map(|t| t.timestamp()),
            },
            &policy,
            now_unix,
        )
        .map_err(|err| err.to_app_error(rid.clone()))?;

        let next_status_str = match next.status {
            nbs_auth::domain::UserStatus::Active => "ACTIVE",
            nbs_auth::domain::UserStatus::Locked => "LOCKED",
            nbs_auth::domain::UserStatus::Disabled => "DISABLED",
        };
        let next_locked_at = next
            .locked_until_epoch_secs
            .and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0));

        let active = users::ActiveModel {
            id: Set(user_row.id),
            status: Set(next_status_str.to_owned()),
            failed_login_count: Set(next.failed_login_count as i32),
            locked_until: Set(next_locked_at),
            updated_at: Set(Utc::now()),
            ..Default::default()
        };
        let _ = active.update(db).await;

        let uid_str = user_row.id.to_string();
        AuditService::record(
            db,
            NewAuditLog {
                actor_user_id: Some(user_row.id),
                action: "AUTH_LOGIN_FAILED",
                resource_type: "user",
                resource_id: Some(&uid_str),
                request_id: rid.as_deref(),
                before_data: None,
                after_data: Some(
                    json!({ "username": username, "failedCount": next.failed_login_count }),
                ),
            },
        )
        .await;

        return Err(AppError::Unauthorized {
            message: "账号或密码错误".to_owned(),
            request_id: rid,
        });
    }

    let now = Utc::now();
    let active = users::ActiveModel {
        id: Set(user_row.id),
        status: Set("ACTIVE".to_owned()),
        failed_login_count: Set(0),
        locked_until: Set(None),
        last_login_at: Set(Some(now)),
        updated_at: Set(now),
        ..Default::default()
    };
    let _ = active.update(db).await;

    let pair = issue_token_pair(&state.config, user_row.id, user_row.permission_version)?;
    store_refresh_jti(
        state.redis(),
        &pair.refresh_jti,
        user_row.id,
        state.config.jwt_refresh_ttl_seconds,
    )
    .await;

    let uid_str = user_row.id.to_string();
    AuditService::record(
        db,
        NewAuditLog {
            actor_user_id: Some(user_row.id),
            action: "AUTH_LOGIN_SUCCESS",
            resource_type: "user",
            resource_id: Some(&uid_str),
            request_id: rid.as_deref(),
            before_data: None,
            after_data: Some(json!({ "username": username })),
        },
    )
    .await;

    let user = UserService::get_by_id(db, user_row.id, rid).await?;
    Ok(Json(TokenResponse {
        access_token: pair.access_token,
        refresh_token: pair.refresh_token,
        token_type: "Bearer",
        expires_in: pair.expires_in,
        user,
    }))
}

pub async fn refresh(
    State(state): State<AppState>,
    req_id: RequestId,
    Json(body): Json<RefreshRequest>,
) -> Result<Json<TokenResponse>, AppError> {
    let rid = Some(req_id.0.clone());
    let db = state.require_db(rid.clone())?;
    let secret = state
        .config
        .jwt_refresh_secret
        .as_deref()
        .ok_or(AppError::Internal {
            request_id: rid.clone(),
        })?;
    let claims = decode_token(secret, &body.refresh_token, "refresh", rid.clone())?;
    let user_id = Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized {
        message: "刷新凭证无效".to_owned(),
        request_id: rid.clone(),
    })?;

    if let Some(valid) = consume_refresh_jti(state.redis(), &claims.jti).await
        && !valid
    {
        return Err(AppError::Unauthorized {
            message: "刷新凭证已撤销或已使用".to_owned(),
            request_id: rid,
        });
    }

    let (auth_user, _) = load_auth_user_from_db(db, state.redis(), user_id, rid.clone()).await?;
    let pair = issue_token_pair(&state.config, user_id, auth_user.permission_version)?;
    store_refresh_jti(
        state.redis(),
        &pair.refresh_jti,
        user_id,
        state.config.jwt_refresh_ttl_seconds,
    )
    .await;

    let user = UserService::get_by_id(db, user_id, rid).await?;
    Ok(Json(TokenResponse {
        access_token: pair.access_token,
        refresh_token: pair.refresh_token,
        token_type: "Bearer",
        expires_in: pair.expires_in,
        user,
    }))
}

pub async fn logout(
    State(state): State<AppState>,
    auth_user: AuthUser,
    body: Option<Json<LogoutRequest>>,
) -> Result<StatusCode, AppError> {
    if let (Some(Json(req)), Some(secret)) = (body, state.config.jwt_refresh_secret.as_deref())
        && let Some(token) = req.refresh_token.as_deref()
        && let Ok(claims) = decode_token(secret, token, "refresh", None)
    {
        let _ = consume_refresh_jti(state.redis(), &claims.jti).await;
    }

    if let Some(db) = state.db() {
        let uid_str = auth_user.id.to_string();
        AuditService::record(
            db,
            NewAuditLog {
                actor_user_id: Some(auth_user.id),
                action: "AUTH_LOGOUT",
                resource_type: "user",
                resource_id: Some(&uid_str),
                request_id: auth_user.request_id.as_deref(),
                before_data: None,
                after_data: None,
            },
        )
        .await;
    }

    Ok(StatusCode::NO_CONTENT)
}

pub async fn me(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> Result<Json<UserItemDto>, AppError> {
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        UserService::get_by_id(db, auth_user.id, auth_user.request_id).await?,
    ))
}

pub async fn me_permissions(auth_user: AuthUser) -> Json<PermissionsResponse> {
    Json(PermissionsResponse {
        user_id: auth_user.id,
        permission_version: auth_user.permission_version,
        permissions: auth_user.permissions.into_iter().collect(),
    })
}
