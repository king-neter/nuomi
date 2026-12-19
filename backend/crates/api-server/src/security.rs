use argon2::Argon2;
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use axum::extract::FromRequestParts;
use chrono::{DateTime, Utc};
use http::header::AUTHORIZATION;
use http::request::Parts;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use nbs_app_core::AppConfig;
use nbs_auth::domain::{UserStatus, ensure_session_active};
use nbs_common::{AppError, RequestId};
use nbs_rbac::domain::validate_permission_code;
use redis::AsyncCommands;
use sea_orm::{ConnectionTrait, DatabaseBackend, DatabaseConnection, Statement, Value};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use uuid::Uuid;

use crate::state::AppState;

pub fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| AppError::Internal { request_id: None })
}

pub fn verify_password(password: &str, password_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(password_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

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
    let access_exp = now + config.jwt_access_ttl_seconds as usize;
    let refresh_exp = now + config.jwt_refresh_ttl_seconds as usize;

    let access_claims = TokenClaims {
        sub: user_id.to_string(),
        jti: Uuid::new_v4().to_string(),
        typ: "access".to_owned(),
        pv: permission_version,
        iat: now,
        exp: access_exp,
    };

    let refresh_jti = Uuid::new_v4().to_string();
    let refresh_claims = TokenClaims {
        sub: user_id.to_string(),
        jti: refresh_jti.clone(),
        typ: "refresh".to_owned(),
        pv: permission_version,
        iat: now,
        exp: refresh_exp,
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
        if validate_permission_code(code).is_err() {
            return false;
        }
        self.permissions.contains(code)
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
    let user_row = db
        .query_one(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT id, username, real_name, phone, status, permission_version, last_login_at \
             FROM users WHERE id = $1",
            vec![Value::Uuid(Some(Box::new(user_id)))],
        ))
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to load user");
            AppError::Internal {
                request_id: request_id.clone(),
            }
        })?
        .ok_or_else(|| AppError::Unauthorized {
            message: "用户不存在或已失效".to_owned(),
            request_id: request_id.clone(),
        })?;

    let status_raw: String = user_row
        .try_get("", "status")
        .map_err(|_| AppError::Internal {
            request_id: request_id.clone(),
        })?;
    let status = parse_user_status(&status_raw);
    ensure_session_active(status).map_err(|err| err.to_app_error(request_id.clone()))?;

    let permission_version: i32 =
        user_row
            .try_get("", "permission_version")
            .map_err(|_| AppError::Internal {
                request_id: request_id.clone(),
            })?;

    let username: String = user_row
        .try_get("", "username")
        .unwrap_or_else(|_| String::new());
    let real_name: Option<String> = user_row.try_get("", "real_name").ok().flatten();
    let phone: Option<String> = user_row.try_get("", "phone").ok().flatten();
    let last_login_at: Option<DateTime<Utc>> = user_row.try_get("", "last_login_at").ok().flatten();

    // 尝试读取 Redis 权限缓存（故障回源 DB，绝不默认放行）
    let cache_key = format!("authz:user:{user_id}:v:{permission_version}");
    let cached_perms: Option<Vec<String>> = if let Some(mut conn) = redis.clone() {
        let raw: Option<String> = conn.get(&cache_key).await.ok().flatten();
        raw.and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
    } else {
        None
    };

    let permissions: BTreeSet<String> = if let Some(list) = cached_perms {
        list.into_iter().collect()
    } else {
        let perm_rows = db
            .query_all(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "SELECT DISTINCT p.permission_code \
                 FROM user_roles ur \
                 JOIN roles r ON r.id = ur.role_id AND r.status = 'ACTIVE' \
                 JOIN role_permissions rp ON rp.role_id = r.id \
                 JOIN permissions p ON p.id = rp.permission_id \
                 WHERE ur.user_id = $1 \
                 ORDER BY p.permission_code",
                vec![Value::Uuid(Some(Box::new(user_id)))],
            ))
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "failed to load permissions");
                AppError::Internal {
                    request_id: request_id.clone(),
                }
            })?;

        let mut set = BTreeSet::new();
        for row in perm_rows {
            if let Ok(code) = row.try_get::<String>("", "permission_code") {
                set.insert(code);
            }
        }

        if let Some(mut conn) = redis
            && let Ok(json) = serde_json::to_string(&set.iter().collect::<Vec<_>>())
        {
            let _: Result<(), _> = conn.set_ex(&cache_key, json, 300).await;
        }
        set
    };

    let role_rows = db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT r.role_code FROM user_roles ur \
             JOIN roles r ON r.id = ur.role_id AND r.status = 'ACTIVE' \
             WHERE ur.user_id = $1 ORDER BY r.role_code",
            vec![Value::Uuid(Some(Box::new(user_id)))],
        ))
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to load roles");
            AppError::Internal {
                request_id: request_id.clone(),
            }
        })?;

    let role_codes = role_rows
        .into_iter()
        .filter_map(|r| r.try_get::<String>("", "role_code").ok())
        .collect();

    Ok((
        AuthUser {
            id: user_id,
            username,
            real_name,
            phone,
            status,
            permission_version,
            permissions,
            role_codes,
            request_id,
        },
        last_login_at,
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

        let (user, _) = load_auth_user_from_db(db, state.redis(), user_id, req_id.clone()).await?;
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

pub async fn bump_user_permission_version(
    db: &DatabaseConnection,
    user_id: Uuid,
) -> Result<(), AppError> {
    db.execute(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        "UPDATE users SET permission_version = permission_version + 1, updated_at = NOW() WHERE id = $1",
        vec![Value::Uuid(Some(Box::new(user_id)))],
    ))
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to bump user permission_version");
        AppError::Internal { request_id: None }
    })?;
    Ok(())
}

pub async fn bump_role_users_permission_version(
    db: &DatabaseConnection,
    role_id: Uuid,
) -> Result<(), AppError> {
    db.execute(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        "UPDATE users SET permission_version = permission_version + 1, updated_at = NOW() \
         WHERE id IN (SELECT user_id FROM user_roles WHERE role_id = $1)",
        vec![Value::Uuid(Some(Box::new(role_id)))],
    ))
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to bump role users permission_version");
        AppError::Internal { request_id: None }
    })?;
    Ok(())
}
