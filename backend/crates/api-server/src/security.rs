//! JWT 签发/校验、Redis 会话撤销检查与 Axum [`AuthUser`] 鉴权提取器。

use app_core::AppConfig;
use app_core::entities::{permissions, role_permissions, roles, user_roles, users};
use auth::domain::{UserStatus, ensure_session_active};
use axum::extract::FromRequestParts;
use chrono::{DateTime, Utc};
use common::{AppError, RequestId};
use http::header::AUTHORIZATION;
use http::request::Parts;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use rbac::domain::validate_permission_code;
use redis::AsyncCommands;
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use uuid::Uuid;

use crate::state::AppState;

pub use app_core::password::{hash_password, verify_password};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenClaims {
    pub sub: String,
    pub jti: String,
    pub typ: String,
    pub pv: i32,
    pub exp: usize,
    pub iat: usize,
}

#[derive(Debug, Clone)]
pub struct IssuedTokenPair {
    pub access_token: String,
    pub refresh_token: String,
    pub refresh_jti: String,
    pub expires_in: u64,
}

pub fn issue_token_pair(
    config: &AppConfig,
    user_id: Uuid,
    permission_version: i32,
) -> Result<IssuedTokenPair, AppError> {
    let access_secret = config
        .jwt_access_secret
        .as_deref()
        .ok_or(AppError::Internal { request_id: None })?;
    let refresh_secret = config
        .jwt_refresh_secret
        .as_deref()
        .ok_or(AppError::Internal { request_id: None })?;

    let now = Utc::now().timestamp() as usize;
    let access_claims = TokenClaims {
        sub: user_id.to_string(),
        jti: Uuid::new_v4().to_string(),
        typ: "access".to_owned(),
        pv: permission_version,
        iat: now,
        exp: now + config.jwt_access_ttl_seconds as usize,
    };
    let refresh_jti = Uuid::new_v4().to_string();
    let refresh_claims = TokenClaims {
        sub: user_id.to_string(),
        jti: refresh_jti.clone(),
        typ: "refresh".to_owned(),
        pv: permission_version,
        iat: now,
        exp: now + config.jwt_refresh_ttl_seconds as usize,
    };

    let header = Header::new(Algorithm::HS256);
    let access_token = encode(
        &header,
        &access_claims,
        &EncodingKey::from_secret(access_secret.as_bytes()),
    )
    .map_err(|_| AppError::Internal { request_id: None })?;
    let refresh_token = encode(
        &header,
        &refresh_claims,
        &EncodingKey::from_secret(refresh_secret.as_bytes()),
    )
    .map_err(|_| AppError::Internal { request_id: None })?;

    Ok(IssuedTokenPair {
        access_token,
        refresh_token,
        refresh_jti,
        expires_in: config.jwt_access_ttl_seconds,
    })
}

pub fn decode_token(
    secret: &str,
    token: &str,
    expected_type: &str,
    request_id: Option<String>,
) -> Result<TokenClaims, AppError> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = true;
    let data = decode::<TokenClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map_err(|_| AppError::Unauthorized {
        message: "登录凭证无效或已过期".to_owned(),
        request_id: request_id.clone(),
    })?;
    if data.claims.typ != expected_type {
        return Err(AppError::Unauthorized {
            message: "凭证类型不匹配".to_owned(),
            request_id,
        });
    }
    Ok(data.claims)
}

#[derive(Debug, Clone)]
pub struct AuditActor {
    pub user_id: Uuid,
    pub username: String,
    pub role_codes: Vec<String>,
}

#[derive(Clone, Default)]
pub struct AuditActorSlot(pub std::sync::Arc<std::sync::Mutex<Option<AuditActor>>>);

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub username: String,
    pub real_name: Option<String>,
    pub phone: Option<String>,
    pub status: UserStatus,
    pub permission_version: i32,
    pub permissions: BTreeSet<String>,
    pub role_codes: Vec<String>,
    pub request_id: Option<String>,
}

impl AuthUser {
    pub fn has_permission(&self, code: &str) -> bool {
        validate_permission_code(code).is_ok() && self.permissions.contains(code)
    }

    pub fn require_permission(&self, code: &str) -> Result<(), AppError> {
        if self.has_permission(code) {
            return Ok(());
        }
        Err(AppError::Forbidden {
            request_id: self.request_id.clone(),
        })
    }

    pub fn require_any_permission(&self, codes: &[&str]) -> Result<(), AppError> {
        if codes.iter().any(|c| self.has_permission(c)) {
            return Ok(());
        }
        Err(AppError::Forbidden {
            request_id: self.request_id.clone(),
        })
    }

    pub fn is_super_admin(&self) -> bool {
        self.role_codes.iter().any(|r| r == "SUPER_ADMIN")
    }

    /// 系统超级管理员（`SUPER_ADMIN`）对业务数据保持严格只读，禁止新增、修改、提交、撤回、审核、锁定或更正。
    pub fn ensure_can_mutate_business_data(&self) -> Result<(), AppError> {
        if self.is_super_admin() {
            return Err(AppError::Forbidden {
                request_id: self.request_id.clone(),
            });
        }
        Ok(())
    }
}

pub fn parse_user_status(raw: &str) -> UserStatus {
    match raw {
        "ACTIVE" => UserStatus::Active,
        "LOCKED" => UserStatus::Locked,
        _ => UserStatus::Disabled,
    }
}

pub async fn load_auth_user_from_db(
    db: &DatabaseConnection,
    redis: Option<redis::aio::ConnectionManager>,
    user_id: Uuid,
    request_id: Option<String>,
) -> Result<(AuthUser, Option<DateTime<Utc>>), AppError> {
    let user = users::Entity::find_by_id(user_id)
        .one(db)
        .await
        .map_err(|_| AppError::Internal {
            request_id: request_id.clone(),
        })?
        .ok_or_else(|| AppError::Unauthorized {
            message: "用户不存在或已失效".to_owned(),
            request_id: request_id.clone(),
        })?;

    let status = parse_user_status(&user.status);
    ensure_session_active(status).map_err(|err| err.to_app_error(request_id.clone()))?;

    let cache_key = format!("authz:user:{user_id}:v:{}", user.permission_version);
    let cached_perms: Option<Vec<String>> = if let Some(mut conn) = redis.clone() {
        let raw: Option<String> = conn.get(&cache_key).await.ok().flatten();
        raw.and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
    } else {
        None
    };

    let ur_binds = user_roles::Entity::find()
        .filter(user_roles::Column::UserId.eq(user_id))
        .all(db)
        .await
        .map_err(|_| AppError::Internal {
            request_id: request_id.clone(),
        })?;
    let role_ids: Vec<Uuid> = ur_binds.into_iter().map(|b| b.role_id).collect();
    let active_roles = if role_ids.is_empty() {
        vec![]
    } else {
        roles::Entity::find()
            .filter(roles::Column::Id.is_in(role_ids))
            .filter(roles::Column::Status.eq("ACTIVE"))
            .all(db)
            .await
            .map_err(|_| AppError::Internal {
                request_id: request_id.clone(),
            })?
    };

    let permissions: BTreeSet<String> = if let Some(list) = cached_perms {
        list.into_iter().collect()
    } else {
        let active_role_ids: Vec<Uuid> = active_roles.iter().map(|r| r.id).collect();
        let mut set = BTreeSet::new();
        if !active_role_ids.is_empty() {
            let rp_binds = role_permissions::Entity::find()
                .filter(role_permissions::Column::RoleId.is_in(active_role_ids))
                .all(db)
                .await
                .map_err(|_| AppError::Internal {
                    request_id: request_id.clone(),
                })?;
            let perm_ids: Vec<Uuid> = rp_binds.into_iter().map(|b| b.permission_id).collect();
            if !perm_ids.is_empty() {
                let perms = permissions::Entity::find()
                    .filter(permissions::Column::Id.is_in(perm_ids))
                    .all(db)
                    .await
                    .map_err(|_| AppError::Internal {
                        request_id: request_id.clone(),
                    })?;
                for p in perms {
                    set.insert(p.permission_code);
                }
            }
        }
        if let Some(mut conn) = redis
            && let Ok(json) = serde_json::to_string(&set.iter().collect::<Vec<_>>())
        {
            let _: Result<(), _> = conn.set_ex(&cache_key, json, 300).await;
        }
        set
    };

    let mut role_codes: Vec<String> = active_roles.into_iter().map(|r| r.role_code).collect();
    role_codes.sort();

    Ok((
        AuthUser {
            id: user.id,
            username: user.username,
            real_name: user.real_name,
            phone: user.phone,
            status,
            permission_version: user.permission_version,
            permissions,
            role_codes,
            request_id,
        },
        user.last_login_at,
    ))
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let req_id = parts
            .extensions
            .get::<RequestId>()
            .map(|r| r.as_str().to_owned());
        let db = state.db().ok_or_else(|| AppError::Internal {
            request_id: req_id.clone(),
        })?;
        let secret =
            state
                .config
                .jwt_access_secret
                .as_deref()
                .ok_or_else(|| AppError::Internal {
                    request_id: req_id.clone(),
                })?;
        let auth_header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized {
                message: "请先登录".to_owned(),
                request_id: req_id.clone(),
            })?;
        let token = auth_header
            .strip_prefix("Bearer ")
            .or_else(|| auth_header.strip_prefix("bearer "))
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| AppError::Unauthorized {
                message: "Authorization 头格式无效".to_owned(),
                request_id: req_id.clone(),
            })?;
        let claims = decode_token(secret, token, "access", req_id.clone())?;
        let user_id = Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized {
            message: "登录凭证无效".to_owned(),
            request_id: req_id.clone(),
        })?;
        let (user, _) = load_auth_user_from_db(db, state.redis(), user_id, req_id).await?;
        if let Some(slot) = parts.extensions.get::<AuditActorSlot>()
            && let Ok(mut guard) = slot.0.lock()
        {
            *guard = Some(AuditActor {
                user_id: user.id,
                username: user.username.clone(),
                role_codes: user.role_codes.clone(),
            });
        }
        Ok(user)
    }
}

pub async fn store_refresh_jti(
    redis: Option<redis::aio::ConnectionManager>,
    jti: &str,
    user_id: Uuid,
    ttl_seconds: u64,
) {
    if let Some(mut conn) = redis {
        let key = format!("auth:refresh:{jti}");
        let _: Result<(), _> = conn.set_ex(&key, user_id.to_string(), ttl_seconds).await;
    }
}

pub async fn consume_refresh_jti(
    redis: Option<redis::aio::ConnectionManager>,
    jti: &str,
) -> Option<bool> {
    let mut conn = redis?;
    let key = format!("auth:refresh:{jti}");
    let deleted: i64 = conn.del(&key).await.ok()?;
    Some(deleted > 0)
}
