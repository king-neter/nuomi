use axum::Json;
use axum::extract::{Path, Query, State};
use chrono::{DateTime, Utc};
use nbs_common::AppError;
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement, TransactionTrait, Value};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::write_audit_log;
use crate::routes::auth::RoleBrief;
use crate::security::{AuthUser, bump_user_permission_version, hash_password};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserListQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub keyword: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserItem {
    pub id: Uuid,
    pub username: String,
    pub real_name: Option<String>,
    pub phone: Option<String>,
    pub status: String,
    pub roles: Vec<RoleBrief>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserListResponse {
    pub items: Vec<UserItem>,
    pub total: i64,
    pub page: u64,
    pub page_size: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateUserRequest {
    pub username: String,
    pub password: String,
    pub real_name: Option<String>,
    pub phone: Option<String>,
    pub role_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUserRequest {
    pub real_name: Option<String>,
    pub phone: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUserStatusRequest {
    pub status: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssignRolesRequest {
    pub role_ids: Vec<Uuid>,
}

async fn load_user_item(
    db: &sea_orm::DatabaseConnection,
    user_id: Uuid,
    rid: Option<String>,
) -> Result<UserItem, AppError> {
    let row = db
        .query_one(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT id, username, real_name, phone, status, last_login_at, created_at \
             FROM users WHERE id = $1",
            vec![Value::Uuid(Some(Box::new(user_id)))],
        ))
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?
        .ok_or_else(|| AppError::NotFound {
            message: "用户不存在".to_owned(),
            request_id: rid.clone(),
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
            request_id: rid.clone(),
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

    Ok(UserItem {
        id: user_id,
        username: row.try_get("", "username").unwrap_or_default(),
        real_name: row.try_get("", "real_name").ok().flatten(),
        phone: row.try_get("", "phone").ok().flatten(),
        status: row.try_get("", "status").unwrap_or_default(),
        roles,
        last_login_at: row.try_get("", "last_login_at").ok().flatten(),
        created_at: row
            .try_get("", "created_at")
            .map_err(|_| AppError::Internal { request_id: rid })?,
    })
}

pub async fn list_users(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<UserListQuery>,
) -> Result<Json<UserListResponse>, AppError> {
    auth_user.require_permission("system:user:list")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let offset = ((page - 1) * page_size) as i64;
    let kw = query
        .keyword
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let (total, rows) = if let Some(k) = kw {
        let pattern = format!("%{k}%");
        let cnt = db
            .query_one(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "SELECT COUNT(*)::BIGINT AS cnt FROM users \
                 WHERE username ILIKE $1 OR COALESCE(real_name, '') ILIKE $1 OR COALESCE(phone, '') ILIKE $1",
                vec![Value::String(Some(Box::new(pattern.clone())))],
            ))
            .await
            .map_err(|_| AppError::Internal { request_id: rid.clone() })?
            .and_then(|r| r.try_get::<i64>("", "cnt").ok())
            .unwrap_or(0);
        let list = db
            .query_all(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "SELECT id FROM users \
                 WHERE username ILIKE $1 OR COALESCE(real_name, '') ILIKE $1 OR COALESCE(phone, '') ILIKE $1 \
                 ORDER BY created_at DESC LIMIT $2 OFFSET $3",
                vec![
                    Value::String(Some(Box::new(pattern))),
                    Value::BigInt(Some(page_size as i64)),
                    Value::BigInt(Some(offset)),
                ],
            ))
            .await
            .map_err(|_| AppError::Internal { request_id: rid.clone() })?;
        (cnt, list)
    } else {
        let cnt = db
            .query_one(Statement::from_string(
                DatabaseBackend::Postgres,
                "SELECT COUNT(*)::BIGINT AS cnt FROM users".to_owned(),
            ))
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .and_then(|r| r.try_get::<i64>("", "cnt").ok())
            .unwrap_or(0);
        let list = db
            .query_all(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "SELECT id FROM users ORDER BY created_at DESC LIMIT $1 OFFSET $2",
                vec![
                    Value::BigInt(Some(page_size as i64)),
                    Value::BigInt(Some(offset)),
                ],
            ))
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        (cnt, list)
    };

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        if let Ok(uid) = row.try_get::<Uuid>("", "id")
            && let Ok(item) = load_user_item(db, uid, rid.clone()).await
        {
            items.push(item);
        }
    }

    Ok(Json(UserListResponse {
        items,
        total,
        page,
        page_size,
    }))
}

pub async fn create_user(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(body): Json<CreateUserRequest>,
) -> Result<Json<UserItem>, AppError> {
    auth_user.require_permission("system:user:create")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let username = body.username.trim();
    if username.len() < 3 || username.len() > 50 {
        return Err(AppError::BadRequest {
            code: "VALIDATION_ERROR".to_owned(),
            message: "用户名长度需在 3-50 字符之间".to_owned(),
            request_id: rid,
        });
    }
    if body.password.len() < 8 {
        return Err(AppError::BadRequest {
            code: "VALIDATION_ERROR".to_owned(),
            message: "初始密码长度至少为 8 位".to_owned(),
            request_id: rid,
        });
    }

    let password_hash = hash_password(&body.password)?;
    let user_id = Uuid::new_v4();
    let txn = db.begin().await.map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let insert_res = txn
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO users (id, username, password_hash, real_name, phone, status) \
             VALUES ($1, $2, $3, $4, $5, 'ACTIVE')",
            vec![
                Value::Uuid(Some(Box::new(user_id))),
                Value::String(Some(Box::new(username.to_owned()))),
                Value::String(Some(Box::new(password_hash))),
                Value::String(
                    body.real_name
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|s| Box::new(s.to_owned())),
                ),
                Value::String(
                    body.phone
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|s| Box::new(s.to_owned())),
                ),
            ],
        ))
        .await;

    if let Err(err) = insert_res {
        let _ = txn.rollback().await;
        let msg = err.to_string();
        if msg.contains("duplicate key") || msg.contains("unique") {
            return Err(AppError::Conflict {
                code: "USERNAME_EXISTS".to_owned(),
                message: "用户名已存在".to_owned(),
                request_id: rid,
            });
        }
        return Err(AppError::Internal { request_id: rid });
    }

    if let Some(role_ids) = &body.role_ids {
        for role_id in role_ids {
            txn.execute(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "INSERT INTO user_roles (user_id, role_id, assigned_by) \
                 VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
                vec![
                    Value::Uuid(Some(Box::new(user_id))),
                    Value::Uuid(Some(Box::new(*role_id))),
                    Value::Uuid(Some(Box::new(auth_user.id))),
                ],
            ))
            .await
            .map_err(|_| AppError::BadRequest {
                code: "INVALID_ROLE".to_owned(),
                message: "包含无效的角色 ID".to_owned(),
                request_id: rid.clone(),
            })?;
        }
    }

    write_audit_log(
        &txn,
        Some(auth_user.id),
        "USER_CREATE",
        "user",
        Some(&user_id.to_string()),
        rid.as_deref(),
        None,
        Some(json!({ "username": username, "realName": body.real_name })),
    )
    .await;

    txn.commit().await.map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    Ok(Json(load_user_item(db, user_id, rid).await?))
}

pub async fn update_user(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateUserRequest>,
) -> Result<Json<UserItem>, AppError> {
    auth_user.require_permission("system:user:update")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let before = load_user_item(db, id, rid.clone()).await?;
    db.execute(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        "UPDATE users SET real_name = $1, phone = $2, updated_at = NOW() WHERE id = $3",
        vec![
            Value::String(
                body.real_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| Box::new(s.to_owned())),
            ),
            Value::String(
                body.phone
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| Box::new(s.to_owned())),
            ),
            Value::Uuid(Some(Box::new(id))),
        ],
    ))
    .await
    .map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let after = load_user_item(db, id, rid.clone()).await?;
    write_audit_log(
        db,
        Some(auth_user.id),
        "USER_UPDATE",
        "user",
        Some(&id.to_string()),
        rid.as_deref(),
        Some(json!({ "realName": before.real_name, "phone": before.phone })),
        Some(json!({ "realName": after.real_name, "phone": after.phone })),
    )
    .await;

    Ok(Json(after))
}

pub async fn update_user_status(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateUserStatusRequest>,
) -> Result<Json<UserItem>, AppError> {
    auth_user.require_permission("system:user:disable")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let next_status = body.status.trim().to_ascii_uppercase();
    if next_status != "ACTIVE" && next_status != "DISABLED" {
        return Err(AppError::BadRequest {
            code: "VALIDATION_ERROR".to_owned(),
            message: "status 必须为 ACTIVE 或 DISABLED".to_owned(),
            request_id: rid,
        });
    }

    if id == auth_user.id && next_status == "DISABLED" {
        return Err(AppError::Conflict {
            code: "CANNOT_DISABLE_SELF".to_owned(),
            message: "不能禁用当前登录账号".to_owned(),
            request_id: rid,
        });
    }

    let before = load_user_item(db, id, rid.clone()).await?;
    db.execute(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        "UPDATE users SET status = $1, permission_version = permission_version + 1, \
         failed_login_count = CASE WHEN $1 = 'ACTIVE' THEN 0 ELSE failed_login_count END, \
         locked_until = CASE WHEN $1 = 'ACTIVE' THEN NULL ELSE locked_until END, \
         updated_at = NOW() WHERE id = $2",
        vec![
            Value::String(Some(Box::new(next_status.clone()))),
            Value::Uuid(Some(Box::new(id))),
        ],
    ))
    .await
    .map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let after = load_user_item(db, id, rid.clone()).await?;
    write_audit_log(
        db,
        Some(auth_user.id),
        "USER_STATUS_CHANGE",
        "user",
        Some(&id.to_string()),
        rid.as_deref(),
        Some(json!({ "status": before.status })),
        Some(json!({ "status": after.status })),
    )
    .await;

    Ok(Json(after))
}

pub async fn assign_user_roles(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<AssignRolesRequest>,
) -> Result<Json<UserItem>, AppError> {
    auth_user.require_permission("system:user:assign-role")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let before = load_user_item(db, id, rid.clone()).await?;

    // 保护最后一个有效超级管理员
    let super_admin_row = db
        .query_one(Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT id FROM roles WHERE role_code = 'SUPER_ADMIN'".to_owned(),
        ))
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

    if let Some(sa_row) = super_admin_row
        && let Ok(sa_id) = sa_row.try_get::<Uuid>("", "id")
    {
        let currently_has_sa = before.roles.iter().any(|r| r.id == sa_id);
        let will_keep_sa = body.role_ids.contains(&sa_id);
        if currently_has_sa && !will_keep_sa {
            let sa_cnt = db
                .query_one(Statement::from_sql_and_values(
                    DatabaseBackend::Postgres,
                    "SELECT COUNT(*)::BIGINT AS cnt FROM user_roles ur \
                     JOIN users u ON u.id = ur.user_id AND u.status = 'ACTIVE' \
                     WHERE ur.role_id = $1",
                    vec![Value::Uuid(Some(Box::new(sa_id)))],
                ))
                .await
                .ok()
                .flatten()
                .and_then(|r| r.try_get::<i64>("", "cnt").ok())
                .unwrap_or(0);

            let target_is_active_sa = before.status == "ACTIVE";
            nbs_rbac::domain::can_remove_super_admin_assignment(
                target_is_active_sa,
                sa_cnt.max(0) as u64,
            )
            .map_err(|err| err.to_app_error(rid.clone()))?;
        }
    }

    let txn = db.begin().await.map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    txn.execute(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        "DELETE FROM user_roles WHERE user_id = $1",
        vec![Value::Uuid(Some(Box::new(id)))],
    ))
    .await
    .map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    for role_id in &body.role_ids {
        txn.execute(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO user_roles (user_id, role_id, assigned_by) \
             VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
            vec![
                Value::Uuid(Some(Box::new(id))),
                Value::Uuid(Some(Box::new(*role_id))),
                Value::Uuid(Some(Box::new(auth_user.id))),
            ],
        ))
        .await
        .map_err(|_| AppError::BadRequest {
            code: "INVALID_ROLE".to_owned(),
            message: "包含无效的角色 ID".to_owned(),
            request_id: rid.clone(),
        })?;
    }

    write_audit_log(
        &txn,
        Some(auth_user.id),
        "USER_ASSIGN_ROLES",
        "user",
        Some(&id.to_string()),
        rid.as_deref(),
        Some(json!({ "roles": before.roles.iter().map(|r| &r.role_code).collect::<Vec<_>>() })),
        Some(json!({ "roleIds": body.role_ids })),
    )
    .await;

    txn.commit().await.map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    bump_user_permission_version(db, id).await?;
    Ok(Json(load_user_item(db, id, rid).await?))
}
