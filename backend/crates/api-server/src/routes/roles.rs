use axum::Json;
use axum::extract::{Path, State};
use http::StatusCode;
use nbs_common::AppError;
use nbs_rbac::domain::{can_delete_role, validate_permission_code};
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement, TransactionTrait, Value};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::write_audit_log;
use crate::security::{AuthUser, bump_role_users_permission_version};
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataScopeDto {
    pub resource_code: String,
    pub scope_type: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleItem {
    pub id: Uuid,
    pub role_code: String,
    pub role_name: String,
    pub description: Option<String>,
    pub is_system: bool,
    pub status: String,
    pub user_count: i64,
    pub permission_count: i64,
    pub data_scopes: Vec<DataScopeDto>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleListResponse {
    pub items: Vec<RoleItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRoleRequest {
    pub role_code: String,
    pub role_name: String,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRoleRequest {
    pub role_name: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RolePermissionsResponse {
    pub role_id: Uuid,
    pub permission_codes: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetRolePermissionsRequest {
    pub permission_codes: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionItem {
    pub id: Uuid,
    pub permission_code: String,
    pub permission_name: String,
    pub permission_type: String,
    pub description: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionListResponse {
    pub items: Vec<PermissionItem>,
}

async fn load_role_item(
    db: &sea_orm::DatabaseConnection,
    role_id: Uuid,
    rid: Option<String>,
) -> Result<RoleItem, AppError> {
    let row = db
        .query_one(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT r.id, r.role_code, r.role_name, r.description, r.is_system, r.status, \
             (SELECT COUNT(*)::BIGINT FROM user_roles ur WHERE ur.role_id = r.id) AS user_count, \
             (SELECT COUNT(*)::BIGINT FROM role_permissions rp WHERE rp.role_id = r.id) AS permission_count \
             FROM roles r WHERE r.id = $1",
            vec![Value::Uuid(Some(Box::new(role_id)))],
        ))
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?
        .ok_or_else(|| AppError::NotFound {
            message: "角色不存在".to_owned(),
            request_id: rid,
        })?;

    let scope_rows = db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT resource_code, scope_type FROM role_data_scopes \
             WHERE role_id = $1 ORDER BY resource_code",
            vec![Value::Uuid(Some(Box::new(role_id)))],
        ))
        .await
        .unwrap_or_default();

    let data_scopes = scope_rows
        .into_iter()
        .filter_map(|r| {
            Some(DataScopeDto {
                resource_code: r.try_get("", "resource_code").ok()?,
                scope_type: r.try_get("", "scope_type").ok()?,
            })
        })
        .collect();

    Ok(RoleItem {
        id: role_id,
        role_code: row.try_get("", "role_code").unwrap_or_default(),
        role_name: row.try_get("", "role_name").unwrap_or_default(),
        description: row.try_get("", "description").ok().flatten(),
        is_system: row.try_get("", "is_system").unwrap_or(false),
        status: row.try_get("", "status").unwrap_or_default(),
        user_count: row.try_get("", "user_count").unwrap_or(0),
        permission_count: row.try_get("", "permission_count").unwrap_or(0),
        data_scopes,
    })
}

pub async fn list_roles(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> Result<Json<RoleListResponse>, AppError> {
    auth_user.require_any_permission(&["system:role:list", "system:user:assign-role"])?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let rows = db
        .query_all(Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT id FROM roles ORDER BY is_system DESC, role_code ASC".to_owned(),
        ))
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        if let Ok(id) = row.try_get::<Uuid>("", "id")
            && let Ok(item) = load_role_item(db, id, rid.clone()).await
        {
            items.push(item);
        }
    }

    Ok(Json(RoleListResponse { items }))
}

pub async fn create_role(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(body): Json<CreateRoleRequest>,
) -> Result<Json<RoleItem>, AppError> {
    auth_user.require_permission("system:role:create")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let role_code = body.role_code.trim().to_ascii_uppercase();
    let role_name = body.role_name.trim();
    if role_code.is_empty() || role_name.is_empty() {
        return Err(AppError::BadRequest {
            code: "VALIDATION_ERROR".to_owned(),
            message: "角色编码和角色名称不能为空".to_owned(),
            request_id: rid,
        });
    }

    let role_id = Uuid::new_v4();
    let res = db
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO roles (id, role_code, role_name, description, is_system, status) \
             VALUES ($1, $2, $3, $4, FALSE, 'ACTIVE')",
            vec![
                Value::Uuid(Some(Box::new(role_id))),
                Value::String(Some(Box::new(role_code.clone()))),
                Value::String(Some(Box::new(role_name.to_owned()))),
                Value::String(
                    body.description
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|s| Box::new(s.to_owned())),
                ),
            ],
        ))
        .await;

    if let Err(err) = res {
        let msg = err.to_string();
        if msg.contains("duplicate key") || msg.contains("unique") {
            return Err(AppError::Conflict {
                code: "ROLE_CODE_EXISTS".to_owned(),
                message: "角色编码已存在".to_owned(),
                request_id: rid,
            });
        }
        return Err(AppError::Internal { request_id: rid });
    }

    write_audit_log(
        db,
        Some(auth_user.id),
        "ROLE_CREATE",
        "role",
        Some(&role_id.to_string()),
        rid.as_deref(),
        None,
        Some(json!({ "roleCode": role_code, "roleName": role_name })),
    )
    .await;

    Ok(Json(load_role_item(db, role_id, rid).await?))
}

pub async fn update_role(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateRoleRequest>,
) -> Result<Json<RoleItem>, AppError> {
    auth_user.require_permission("system:role:update")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let before = load_role_item(db, id, rid.clone()).await?;
    let next_name = body
        .role_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&before.role_name);

    db.execute(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        "UPDATE roles SET role_name = $1, description = $2, updated_at = NOW() WHERE id = $3",
        vec![
            Value::String(Some(Box::new(next_name.to_owned()))),
            Value::String(
                body.description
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

    let after = load_role_item(db, id, rid.clone()).await?;
    write_audit_log(
        db,
        Some(auth_user.id),
        "ROLE_UPDATE",
        "role",
        Some(&id.to_string()),
        rid.as_deref(),
        Some(json!({ "roleName": before.role_name, "description": before.description })),
        Some(json!({ "roleName": after.role_name, "description": after.description })),
    )
    .await;

    Ok(Json(after))
}

pub async fn delete_role(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    auth_user.require_permission("system:role:delete")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let role = load_role_item(db, id, rid.clone()).await?;
    can_delete_role(
        &role.role_code,
        role.is_system,
        role.user_count.max(0) as u64,
    )
    .map_err(|err| err.to_app_error(rid.clone()))?;

    db.execute(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        "DELETE FROM roles WHERE id = $1",
        vec![Value::Uuid(Some(Box::new(id)))],
    ))
    .await
    .map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    write_audit_log(
        db,
        Some(auth_user.id),
        "ROLE_DELETE",
        "role",
        Some(&id.to_string()),
        rid.as_deref(),
        Some(json!({ "roleCode": role.role_code, "roleName": role.role_name })),
        None,
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_role_permissions(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<RolePermissionsResponse>, AppError> {
    auth_user.require_any_permission(&["system:role:assign-permission", "system:role:list"])?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let rows = db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT p.permission_code FROM role_permissions rp \
             JOIN permissions p ON p.id = rp.permission_id \
             WHERE rp.role_id = $1 ORDER BY p.permission_code",
            vec![Value::Uuid(Some(Box::new(id)))],
        ))
        .await
        .map_err(|_| AppError::Internal { request_id: rid })?;

    let permission_codes = rows
        .into_iter()
        .filter_map(|r| r.try_get::<String>("", "permission_code").ok())
        .collect();

    Ok(Json(RolePermissionsResponse {
        role_id: id,
        permission_codes,
    }))
}

pub async fn set_role_permissions(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<SetRolePermissionsRequest>,
) -> Result<Json<RolePermissionsResponse>, AppError> {
    auth_user.require_permission("system:role:assign-permission")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    for code in &body.permission_codes {
        validate_permission_code(code).map_err(|err| err.to_app_error(rid.clone()))?;
    }

    let role = load_role_item(db, id, rid.clone()).await?;
    let before_rows = db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT p.permission_code FROM role_permissions rp \
             JOIN permissions p ON p.id = rp.permission_id \
             WHERE rp.role_id = $1 ORDER BY p.permission_code",
            vec![Value::Uuid(Some(Box::new(id)))],
        ))
        .await
        .unwrap_or_default();
    let before_codes: Vec<String> = before_rows
        .into_iter()
        .filter_map(|r| r.try_get("", "permission_code").ok())
        .collect();

    let txn = db.begin().await.map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    txn.execute(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        "DELETE FROM role_permissions WHERE role_id = $1",
        vec![Value::Uuid(Some(Box::new(id)))],
    ))
    .await
    .map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    for code in &body.permission_codes {
        txn.execute(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO role_permissions (role_id, permission_id) \
             SELECT $1, id FROM permissions WHERE permission_code = $2 \
             ON CONFLICT DO NOTHING",
            vec![
                Value::Uuid(Some(Box::new(id))),
                Value::String(Some(Box::new(code.clone()))),
            ],
        ))
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;
    }

    write_audit_log(
        &txn,
        Some(auth_user.id),
        "ROLE_ASSIGN_PERMISSIONS",
        "role",
        Some(&id.to_string()),
        rid.as_deref(),
        Some(json!({ "roleCode": role.role_code, "permissions": before_codes })),
        Some(json!({ "roleCode": role.role_code, "permissions": body.permission_codes })),
    )
    .await;

    txn.commit().await.map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    bump_role_users_permission_version(db, id).await?;
    get_role_permissions(State(state), auth_user, Path(id)).await
}

pub async fn list_permissions(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> Result<Json<PermissionListResponse>, AppError> {
    auth_user
        .require_any_permission(&["system:permission:list", "system:role:assign-permission"])?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let rows = db
        .query_all(Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT id, permission_code, permission_name, permission_type, description \
             FROM permissions ORDER BY permission_code ASC"
                .to_owned(),
        ))
        .await
        .map_err(|_| AppError::Internal { request_id: rid })?;

    let items = rows
        .into_iter()
        .filter_map(|r| {
            Some(PermissionItem {
                id: r.try_get("", "id").ok()?,
                permission_code: r.try_get("", "permission_code").ok()?,
                permission_name: r.try_get("", "permission_name").ok()?,
                permission_type: r.try_get("", "permission_type").unwrap_or_default(),
                description: r.try_get("", "description").ok().flatten(),
            })
        })
        .collect();

    Ok(Json(PermissionListResponse { items }))
}
