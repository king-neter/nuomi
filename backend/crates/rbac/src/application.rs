//! nbs-rbac Application Service（等价于 Java @Service）。

use chrono::Utc;
use nbs_app_core::entities::roles;
use nbs_audit::application::AuditService;
use nbs_audit::infrastructure::NewAuditLog;
use nbs_common::AppError;
use sea_orm::{DatabaseConnection, Set, TransactionTrait};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::domain::{
    RbacError, can_delete_role, validate_data_scope_items, validate_permission_code,
};
use crate::infrastructure::RbacRepository;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataScopeDto {
    pub resource_code: String,
    pub scope_type: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleItemDto {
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleListResponse {
    pub items: Vec<RoleItemDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRoleCmd {
    pub role_code: String,
    pub role_name: String,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRoleCmd {
    pub role_name: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RolePermissionsResponse {
    pub role_id: Uuid,
    pub permission_codes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionItemDto {
    pub id: Uuid,
    pub permission_code: String,
    pub permission_name: String,
    pub permission_type: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionListResponse {
    pub items: Vec<PermissionItemDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyRoleCmd {
    pub role_code: String,
    pub role_name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleUserBriefDto {
    pub id: Uuid,
    pub username: String,
    pub real_name: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetDataScopeItem {
    pub resource_code: String,
    pub scope_type: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleDataScopesResponse {
    pub role_id: Uuid,
    pub data_scopes: Vec<DataScopeDto>,
}

fn normalize_opt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

pub struct RbacService;

impl RbacService {
    async fn hydrate_role(
        db: &DatabaseConnection,
        role: roles::Model,
        rid: Option<String>,
    ) -> Result<RoleItemDto, AppError> {
        let user_count = RbacRepository::count_role_users(db, role.id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })? as i64;
        let permission_count = RbacRepository::count_role_permissions(db, role.id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })? as i64;
        let scopes = RbacRepository::list_role_data_scopes(db, role.id)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;

        Ok(RoleItemDto {
            id: role.id,
            role_code: role.role_code,
            role_name: role.role_name,
            description: role.description,
            is_system: role.is_system,
            status: role.status,
            user_count,
            permission_count,
            data_scopes: scopes
                .into_iter()
                .map(|s| DataScopeDto {
                    resource_code: s.resource_code,
                    scope_type: s.scope_type,
                })
                .collect(),
        })
    }

    pub async fn get_role(
        db: &DatabaseConnection,
        id: Uuid,
        rid: Option<String>,
    ) -> Result<RoleItemDto, AppError> {
        let role = RbacRepository::find_role_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "角色不存在".to_owned(),
                request_id: rid.clone(),
            })?;
        Self::hydrate_role(db, role, rid).await
    }

    pub async fn list_roles(
        db: &DatabaseConnection,
        rid: Option<String>,
    ) -> Result<RoleListResponse, AppError> {
        let rows = RbacRepository::list_roles(db)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let mut items = Vec::with_capacity(rows.len());
        for role in rows {
            items.push(Self::hydrate_role(db, role, rid.clone()).await?);
        }
        Ok(RoleListResponse { items })
    }

    pub async fn create_role(
        db: &DatabaseConnection,
        actor_id: Uuid,
        cmd: CreateRoleCmd,
        rid: Option<String>,
    ) -> Result<RoleItemDto, AppError> {
        let role_code = cmd.role_code.trim().to_ascii_uppercase();
        let role_name = cmd.role_name.trim();
        if role_code.is_empty() || role_name.is_empty() {
            return Err(AppError::BadRequest {
                code: "VALIDATION_ERROR".to_owned(),
                message: "角色编码和角色名称不能为空".to_owned(),
                request_id: rid,
            });
        }

        let role_id = Uuid::new_v4();
        let now = Utc::now();
        let active = roles::ActiveModel {
            id: Set(role_id),
            role_code: Set(role_code.clone()),
            role_name: Set(role_name.to_owned()),
            description: Set(normalize_opt(cmd.description.as_deref())),
            is_system: Set(false),
            status: Set("ACTIVE".to_owned()),
            created_at: Set(now),
            updated_at: Set(now),
        };

        let created = RbacRepository::insert_role(db, active)
            .await
            .map_err(|err| {
                let msg = err.to_string();
                if msg.contains("duplicate key") || msg.contains("unique") {
                    AppError::Conflict {
                        code: "ROLE_CODE_EXISTS".to_owned(),
                        message: "角色编码已存在".to_owned(),
                        request_id: rid.clone(),
                    }
                } else {
                    AppError::Internal {
                        request_id: rid.clone(),
                    }
                }
            })?;

        let rid_str = role_id.to_string();
        AuditService::record(
            db,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "ROLE_CREATE",
                resource_type: "role",
                resource_id: Some(&rid_str),
                request_id: rid.as_deref(),
                before_data: None,
                after_data: Some(json!({ "roleCode": role_code, "roleName": role_name })),
            },
        )
        .await;

        Self::hydrate_role(db, created, rid).await
    }

    pub async fn update_role(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        cmd: UpdateRoleCmd,
        rid: Option<String>,
    ) -> Result<RoleItemDto, AppError> {
        let before = RbacRepository::find_role_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "角色不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let next_name =
            normalize_opt(cmd.role_name.as_deref()).unwrap_or_else(|| before.role_name.clone());
        let next_desc = normalize_opt(cmd.description.as_deref());

        let after = RbacRepository::update_role(db, id, next_name, next_desc)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let rid_str = id.to_string();
        AuditService::record(
            db,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "ROLE_UPDATE",
                resource_type: "role",
                resource_id: Some(&rid_str),
                request_id: rid.as_deref(),
                before_data: Some(
                    json!({ "roleName": before.role_name, "description": before.description }),
                ),
                after_data: Some(
                    json!({ "roleName": after.role_name, "description": after.description }),
                ),
            },
        )
        .await;

        Self::hydrate_role(db, after, rid).await
    }

    pub async fn delete_role(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        rid: Option<String>,
    ) -> Result<(), AppError> {
        let role = Self::get_role(db, id, rid.clone()).await?;
        can_delete_role(
            &role.role_code,
            role.is_system,
            role.user_count.max(0) as u64,
        )
        .map_err(|e| e.to_app_error(rid.clone()))?;

        RbacRepository::delete_role(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let rid_str = id.to_string();
        AuditService::record(
            db,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "ROLE_DELETE",
                resource_type: "role",
                resource_id: Some(&rid_str),
                request_id: rid.as_deref(),
                before_data: Some(
                    json!({ "roleCode": role.role_code, "roleName": role.role_name }),
                ),
                after_data: None,
            },
        )
        .await;

        Ok(())
    }

    pub async fn get_role_permissions(
        db: &DatabaseConnection,
        role_id: Uuid,
        rid: Option<String>,
    ) -> Result<RolePermissionsResponse, AppError> {
        let permission_codes = RbacRepository::list_role_permission_codes(db, role_id)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;
        Ok(RolePermissionsResponse {
            role_id,
            permission_codes,
        })
    }

    pub async fn set_role_permissions(
        db: &DatabaseConnection,
        actor_id: Uuid,
        role_id: Uuid,
        permission_codes: &[String],
        rid: Option<String>,
    ) -> Result<RolePermissionsResponse, AppError> {
        for code in permission_codes {
            validate_permission_code(code).map_err(|e| e.to_app_error(rid.clone()))?;
        }
        let role = RbacRepository::find_role_by_id(db, role_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "角色不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let before_codes = RbacRepository::list_role_permission_codes(db, role_id)
            .await
            .unwrap_or_default();

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        RbacRepository::replace_role_permissions(&txn, role_id, permission_codes)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        RbacRepository::bump_users_version_for_role(&txn, role_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let rid_str = role_id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "ROLE_ASSIGN_PERMISSIONS",
                resource_type: "role",
                resource_id: Some(&rid_str),
                request_id: rid.as_deref(),
                before_data: Some(
                    json!({ "roleCode": role.role_code, "permissions": before_codes }),
                ),
                after_data: Some(
                    json!({ "roleCode": role.role_code, "permissions": permission_codes }),
                ),
            },
        )
        .await;

        txn.commit().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        Self::get_role_permissions(db, role_id, rid).await
    }

    pub async fn list_permissions(
        db: &DatabaseConnection,
        rid: Option<String>,
    ) -> Result<PermissionListResponse, AppError> {
        let rows = RbacRepository::list_all_permissions(db)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;
        Ok(PermissionListResponse {
            items: rows
                .into_iter()
                .map(|p| PermissionItemDto {
                    id: p.id,
                    permission_code: p.permission_code,
                    permission_name: p.permission_name,
                    permission_type: p.permission_type,
                    description: p.description,
                })
                .collect(),
        })
    }

    pub async fn copy_role(
        db: &DatabaseConnection,
        actor_id: Uuid,
        source_role_id: Uuid,
        cmd: CopyRoleCmd,
        rid: Option<String>,
    ) -> Result<RoleItemDto, AppError> {
        let role_code = cmd.role_code.trim().to_ascii_uppercase();
        let role_name = cmd.role_name.trim();
        if role_code.is_empty() || role_name.is_empty() {
            return Err(AppError::BadRequest {
                code: "VALIDATION_ERROR".to_owned(),
                message: "角色编码和角色名称不能为空".to_owned(),
                request_id: rid,
            });
        }

        let source = RbacRepository::find_role_by_id(db, source_role_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "源角色不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let new_role_id = Uuid::new_v4();
        let now = Utc::now();
        let active = roles::ActiveModel {
            id: Set(new_role_id),
            role_code: Set(role_code.clone()),
            role_name: Set(role_name.to_owned()),
            description: Set(normalize_opt(cmd.description.as_deref())),
            is_system: Set(false),
            status: Set("ACTIVE".to_owned()),
            created_at: Set(now),
            updated_at: Set(now),
        };

        let created = match RbacRepository::insert_role(&txn, active).await {
            Ok(m) => m,
            Err(err) => {
                let _ = txn.rollback().await;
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
        };

        let copied_permissions =
            RbacRepository::copy_role_permissions(&txn, source_role_id, new_role_id)
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?;
        let copied_data_scopes =
            RbacRepository::copy_role_data_scopes(&txn, source_role_id, new_role_id)
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?;
        let copied_menus = RbacRepository::copy_role_menus(&txn, source_role_id, new_role_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let rid_str = new_role_id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "ROLE_COPY",
                resource_type: "role",
                resource_id: Some(&rid_str),
                request_id: rid.as_deref(),
                before_data: Some(json!({
                    "sourceRoleId": source_role_id,
                    "sourceRoleCode": source.role_code,
                    "sourceRoleName": source.role_name,
                })),
                after_data: Some(json!({
                    "roleCode": role_code,
                    "roleName": role_name,
                    "isSystem": false,
                    "copiedPermissions": copied_permissions,
                    "copiedDataScopes": copied_data_scopes,
                    "copiedMenus": copied_menus,
                })),
            },
        )
        .await;

        txn.commit().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        Self::hydrate_role(db, created, rid).await
    }

    pub async fn list_role_users(
        db: &DatabaseConnection,
        role_id: Uuid,
        rid: Option<String>,
    ) -> Result<Vec<RoleUserBriefDto>, AppError> {
        RbacRepository::find_role_by_id(db, role_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "角色不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let rows = RbacRepository::list_role_users(db, role_id)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;

        Ok(rows
            .into_iter()
            .map(|u| RoleUserBriefDto {
                id: u.id,
                username: u.username,
                real_name: u.real_name,
                status: u.status,
            })
            .collect())
    }

    pub async fn get_role_data_scopes(
        db: &DatabaseConnection,
        role_id: Uuid,
        rid: Option<String>,
    ) -> Result<RoleDataScopesResponse, AppError> {
        RbacRepository::find_role_by_id(db, role_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "角色不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let rows = RbacRepository::list_role_data_scopes(db, role_id)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;

        Ok(RoleDataScopesResponse {
            role_id,
            data_scopes: rows
                .into_iter()
                .map(|s| DataScopeDto {
                    resource_code: s.resource_code,
                    scope_type: s.scope_type,
                })
                .collect(),
        })
    }

    pub async fn set_role_data_scopes(
        db: &DatabaseConnection,
        actor_id: Uuid,
        role_id: Uuid,
        scopes: &[SetDataScopeItem],
        rid: Option<String>,
    ) -> Result<RoleDataScopesResponse, AppError> {
        let raw_items: Vec<(String, String)> = scopes
            .iter()
            .map(|s| (s.resource_code.clone(), s.scope_type.clone()))
            .collect();
        let normalized = validate_data_scope_items(&raw_items).map_err(|err| match err {
            RbacError::UnsupportedDataScope => AppError::BadRequest {
                code: "UNSUPPORTED_DATA_SCOPE".to_owned(),
                message: "暂不支持 CUSTOM 数据范围配置，请选择 ALL / STORE / SELF".to_owned(),
                request_id: rid.clone(),
            },
            other => other.to_app_error(rid.clone()),
        })?;

        let role = RbacRepository::find_role_by_id(db, role_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "角色不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let before_scopes: Vec<DataScopeDto> = RbacRepository::list_role_data_scopes(db, role_id)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|s| DataScopeDto {
                resource_code: s.resource_code,
                scope_type: s.scope_type,
            })
            .collect();

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        RbacRepository::replace_role_data_scopes(&txn, role_id, &normalized)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        RbacRepository::bump_users_version_for_role(&txn, role_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let after_scopes: Vec<DataScopeDto> = normalized
            .iter()
            .map(|(resource_code, scope_type)| DataScopeDto {
                resource_code: resource_code.clone(),
                scope_type: scope_type.clone(),
            })
            .collect();

        let rid_str = role_id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "ROLE_SET_DATA_SCOPES",
                resource_type: "role",
                resource_id: Some(&rid_str),
                request_id: rid.as_deref(),
                before_data: Some(json!({
                    "roleCode": role.role_code,
                    "dataScopes": before_scopes,
                })),
                after_data: Some(json!({
                    "roleCode": role.role_code,
                    "dataScopes": after_scopes,
                })),
            },
        )
        .await;

        txn.commit().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        Self::get_role_data_scopes(db, role_id, rid).await
    }
}
