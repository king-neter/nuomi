use axum::Json;
use axum::extract::State;
use chrono::{DateTime, Utc};
use http::StatusCode;
use nbs_auth::domain::{LockoutPolicy, LoginFailureState, ensure_can_login, record_failed_login};
use nbs_common::{AppError, RequestId};
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement, Value};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::write_audit_log;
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
pub struct RoleBrief {
    pub id: Uuid,
    pub role_code: String,
    pub role_name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSummary {
    pub id: Uuid,
    pub username: String,
    pub real_name: Option<String>,
    pub phone: Option<String>,
    pub status: String,
    pub roles: Vec<RoleBrief>,
    pub last_login_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: &'static str,
    pub expires_in: u64,
    pub user: UserSummary,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionsResponse {
    pub user_id: Uuid,
    pub permission_version: i32,
    pub permissions: Vec<String>,
}

pub async fn load_user_summary(
    db: &sea_orm::DatabaseConnection,
    user_id: Uuid,
    request_id: Option<String>,
) -> Result<UserSummary, AppError> {
    let row = db
        .query_one(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT id, username, real_name, phone, status, last_login_at FROM users WHERE id = $1",
            vec![Value::Uuid(Some(Box::new(user_id)))],
        ))
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to load user summary");
            AppError::Internal {
                request_id: request_id.clone(),
            }
        })?
        .ok_or_else(|| AppError::NotFound {
            message: "用户不存在".to_owned(),
            request_id: request_id.clone(),
        })?;

    let role_rows = db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT r.id, r.role_code, r.role_name \
             FROM user_roles ur JOIN roles r ON r.id = ur.role_id \
             WHERE ur.user_id = $1 ORDER BY r.role_code",
            vec![Value::Uuid(Some(Box::new(user_id)))],
        ))
        .await
        .map_err(|_| AppError::Internal {
            request_id: request_id.clone(),
        })?;

    let roles = role_rows
        .into_iter()
        .filter_map(|r| {
            Some(RoleBrief {
                id: r.try_get("", "id").ok()?,
                role_code: r.try_get("", "role_code").ok()?,
                role_name: r.try_get("", "role_name").ok()?,
            })
        })
        .collect();

    Ok(UserSummary {
        id: row.try_get("", "id").unwrap_or(user_id),
        username: row.try_get("", "username").unwrap_or_default(),
        real_name: row.try_get("", "real_name").ok().flatten(),
        phone: row.try_get("", "phone").ok().flatten(),
        status: row.try_get("", "status").unwrap_or_default(),
        roles,
        last_login_at: row.try_get("", "last_login_at").ok().flatten(),
    })
}

pub async fn login(
    State(state): State<AppState>,
    req_id: RequestId,
    Json(body): Json<LoginRequest>,
) -> Result<Json<TokenResponse>, AppError> {
    let rid = Some(req_id.0.clone());
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let username = body.username.trim();
    if username.is_empty() || body.password.is_empty() {
        return Err(AppError::BadRequest {
            code: "VALIDATION_ERROR".to_owned(),
            message: "用户名和密码不能为空".to_owned(),
            request_id: rid,
        });
    }

    let row = db
        .query_one(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT id, password_hash, status, failed_login_count, locked_until, permission_version \
             FROM users WHERE username = $1",
            vec![Value::String(Some(Box::new(username.to_owned())))],
        ))
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to query user for login");
            AppError::Internal { request_id: rid.clone() }
        })?
        .ok_or_else(|| AppError::Unauthorized {
            message: "账号或密码错误".to_owned(),
            request_id: rid.clone(),
        })?;

    let user_id: Uuid = row.try_get("", "id").map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;
    let password_hash: Option<String> = row.try_get("", "password_hash").ok().flatten();
    let status_raw: String = row.try_get("", "status").unwrap_or_default();
    let status = parse_user_status(&status_raw);
    let failed_count: i32 = row.try_get("", "failed_login_count").unwrap_or(0);
    let locked_until: Option<DateTime<Utc>> = row.try_get("", "locked_until").ok().flatten();
    let locked_until_unix = locked_until.map(|t| t.timestamp());
    let permission_version: i32 = row.try_get("", "permission_version").unwrap_or(1);

    let now_unix = Utc::now().timestamp();
    ensure_can_login(status, locked_until_unix, now_unix)
        .map_err(|err| err.to_app_error(rid.clone()))?;

    let valid_pw = password_hash
        .as_deref()
        .is_some_and(|h| verify_password(&body.password, h));

    if !valid_pw {
        let policy = LockoutPolicy::new(5, 900).map_err(|err| err.to_app_error(rid.clone()))?;
        let current_state = LoginFailureState {
            status,
            failed_login_count: failed_count.max(0) as u32,
            locked_until_epoch_secs: locked_until_unix,
        };
        let next = record_failed_login(&current_state, &policy, now_unix)
            .map_err(|err| err.to_app_error(rid.clone()))?;
        let next_status_str = match next.status {
            nbs_auth::domain::UserStatus::Active => "ACTIVE",
            nbs_auth::domain::UserStatus::Locked => "LOCKED",
            nbs_auth::domain::UserStatus::Disabled => "DISABLED",
        };
        let next_locked_at = next
            .locked_until_epoch_secs
            .and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0));

        let _ = db
            .execute(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "UPDATE users SET status = $1, failed_login_count = $2, locked_until = $3, updated_at = NOW() \
                 WHERE id = $4",
                vec![
                    Value::String(Some(Box::new(next_status_str.to_owned()))),
                    Value::Int(Some(next.failed_login_count as i32)),
                    Value::ChronoDateTimeUtc(next_locked_at.map(Box::new)),
                    Value::Uuid(Some(Box::new(user_id))),
                ],
            ))
            .await;

        write_audit_log(
            db,
            Some(user_id),
            "AUTH_LOGIN_FAILED",
            "user",
            Some(&user_id.to_string()),
            rid.as_deref(),
            None,
            Some(json!({ "username": username, "failedCount": next.failed_login_count })),
        )
        .await;

        return Err(AppError::Unauthorized {
            message: "账号或密码错误".to_owned(),
            request_id: rid,
        });
    }

    let _ = db
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE users SET status = 'ACTIVE', failed_login_count = 0, locked_until = NULL, \
             last_login_at = NOW(), updated_at = NOW() WHERE id = $1",
            vec![Value::Uuid(Some(Box::new(user_id)))],
        ))
        .await;

    let pair = issue_token_pair(&state.config, user_id, permission_version)?;
    store_refresh_jti(
        state.redis(),
        &pair.refresh_jti,
        user_id,
        state.config.jwt_refresh_ttl_seconds,
    )
    .await;

    let user = load_user_summary(db, user_id, rid.clone()).await?;
    write_audit_log(
        db,
        Some(user_id),
        "AUTH_LOGIN_SUCCESS",
        "user",
        Some(&user_id.to_string()),
        rid.as_deref(),
        None,
        Some(json!({ "username": username })),
    )
    .await;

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
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;
    let secret = state
        .config
        .jwt_refresh_secret
        .as_deref()
        .ok_or_else(|| AppError::Internal {
            request_id: rid.clone(),
        })?;

    let claims = decode_token(secret, &body.refresh_token, "refresh", rid.clone())?;
    let user_id = Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized {
        message: "刷新凭证无效".to_owned(),
        request_id: rid.clone(),
    })?;

    // Redis 可用时校验并消耗旧 refresh jti（防止重放）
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

    let user = load_user_summary(db, user_id, rid).await?;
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
        write_audit_log(
            db,
            Some(auth_user.id),
            "AUTH_LOGOUT",
            "user",
            Some(&auth_user.id.to_string()),
            auth_user.request_id.as_deref(),
            None,
            None,
        )
        .await;
    }

    Ok(StatusCode::NO_CONTENT)
}

pub async fn me(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> Result<Json<UserSummary>, AppError> {
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: auth_user.request_id.clone(),
    })?;
    let summary = load_user_summary(db, auth_user.id, auth_user.request_id).await?;
    Ok(Json(summary))
}

pub async fn me_permissions(auth_user: AuthUser) -> Json<PermissionsResponse> {
    Json(PermissionsResponse {
        user_id: auth_user.id,
        permission_version: auth_user.permission_version,
        permissions: auth_user.permissions.into_iter().collect(),
    })
}
