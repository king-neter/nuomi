//! nbs-user Application Service（等价于 Java @Service：校验、事务、超管保护、审计）。

use chrono::{DateTime, Utc};
use nbs_app_core::entities::users;
use nbs_app_core::password::hash_password;
use nbs_audit::application::AuditService;
use nbs_audit::infrastructure::NewAuditLog;
use nbs_common::AppError;
use nbs_rbac::domain::can_remove_super_admin_assignment;
use sea_orm::{DatabaseConnection, Set, TransactionTrait};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::infrastructure::UserRepository;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleBriefDto {
    pub id: Uuid,
    pub role_code: String,
    pub role_name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserItemDto {
    pub id: Uuid,
    pub username: String,
    pub real_name: Option<String>,
    pub phone: Option<String>,
    pub status: String,
    pub roles: Vec<RoleBriefDto>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserListResponse {
    pub items: Vec<UserItemDto>,
    pub total: i64,
    pub page: u64,
    pub page_size: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateUserCmd {
    pub username: String,
    pub password: String,
    pub real_name: Option<String>,
    pub phone: Option<String>,
    pub role_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUserCmd {
    pub real_name: Option<String>,
    pub phone: Option<String>,
}

fn normalize_opt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn to_dto(user: users::Model, roles: Vec<nbs_app_core::entities::roles::Model>) -> UserItemDto {
    UserItemDto {
        id: user.id,
        username: user.username,
        real_name: user.real_name,
        phone: user.phone,
        status: user.status,
        roles: roles
            .into_iter()
            .map(|r| RoleBriefDto {
                id: r.id,
                role_code: r.role_code,
                role_name: r.role_name,
            })
            .collect(),
        last_login_at: user.last_login_at,
        created_at: user.created_at,
    }
}

pub struct UserService;

impl UserService {
    pub async fn get_by_id(
        db: &DatabaseConnection,
        id: Uuid,
        rid: Option<String>,
    ) -> Result<UserItemDto, AppError> {
        let user = UserRepository::find_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "用户不存在".to_owned(),
                request_id: rid.clone(),
            })?;
        let mut roles_map = UserRepository::load_roles_for_users(db, &[id])
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;
        Ok(to_dto(user, roles_map.remove(&id).unwrap_or_default()))
    }

    pub async fn list_page(
        db: &DatabaseConnection,
        keyword: Option<&str>,
        page: u64,
        page_size: u64,
        rid: Option<String>,
    ) -> Result<UserListResponse, AppError> {
        let page = page.max(1);
        let page_size = page_size.clamp(1, 100);
        let (rows, total) = UserRepository::list_page(db, keyword, page, page_size)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let ids: Vec<Uuid> = rows.iter().map(|u| u.id).collect();
        let mut roles_map = UserRepository::load_roles_for_users(db, &ids)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;
        let items = rows
            .into_iter()
            .map(|u| {
                let rs = roles_map.remove(&u.id).unwrap_or_default();
                to_dto(u, rs)
            })
            .collect();
        Ok(UserListResponse {
            items,
            total,
            page,
            page_size,
        })
    }

    pub async fn create(
        db: &DatabaseConnection,
        actor_id: Uuid,
        cmd: CreateUserCmd,
        rid: Option<String>,
    ) -> Result<UserItemDto, AppError> {
        let username = cmd.username.trim();
        if username.len() < 3 || username.len() > 50 {
            return Err(AppError::BadRequest {
                code: "VALIDATION_ERROR".to_owned(),
                message: "用户名长度需在 3-50 字符之间".to_owned(),
                request_id: rid,
            });
        }
        if cmd.password.len() < 8 {
            return Err(AppError::BadRequest {
                code: "VALIDATION_ERROR".to_owned(),
                message: "初始密码长度至少为 8 位".to_owned(),
                request_id: rid,
            });
        }

        let password_hash = hash_password(&cmd.password).map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;
        let user_id = Uuid::new_v4();
        let now = Utc::now();

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let active = users::ActiveModel {
            id: Set(user_id),
            username: Set(username.to_owned()),
            password_hash: Set(Some(password_hash)),
            real_name: Set(normalize_opt(cmd.real_name.as_deref())),
            phone: Set(normalize_opt(cmd.phone.as_deref())),
            status: Set("ACTIVE".to_owned()),
            permission_version: Set(1),
            failed_login_count: Set(0),
            locked_until: Set(None),
            last_login_at: Set(None),
            created_at: Set(now),
            updated_at: Set(now),
        };

        if let Err(err) = UserRepository::insert(&txn, active).await {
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

        if let Some(role_ids) = &cmd.role_ids {
            UserRepository::replace_roles(&txn, user_id, role_ids, actor_id)
                .await
                .map_err(|_| AppError::BadRequest {
                    code: "INVALID_ROLE".to_owned(),
                    message: "包含无效的角色 ID".to_owned(),
                    request_id: rid.clone(),
                })?;
        }

        let uid_str = user_id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "USER_CREATE",
                resource_type: "user",
                resource_id: Some(&uid_str),
                request_id: rid.as_deref(),
                before_data: None,
                after_data: Some(json!({ "username": username, "realName": cmd.real_name })),
            },
        )
        .await;

        txn.commit().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        Self::get_by_id(db, user_id, rid).await
    }

    pub async fn update(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        cmd: UpdateUserCmd,
        rid: Option<String>,
    ) -> Result<UserItemDto, AppError> {
        let before = UserRepository::find_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "用户不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let after = UserRepository::update_profile(
            db,
            id,
            normalize_opt(cmd.real_name.as_deref()),
            normalize_opt(cmd.phone.as_deref()),
        )
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let uid_str = id.to_string();
        AuditService::record(
            db,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "USER_UPDATE",
                resource_type: "user",
                resource_id: Some(&uid_str),
                request_id: rid.as_deref(),
                before_data: Some(json!({ "realName": before.real_name, "phone": before.phone })),
                after_data: Some(json!({ "realName": after.real_name, "phone": after.phone })),
            },
        )
        .await;

        Self::get_by_id(db, id, rid).await
    }

    pub async fn update_status(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        status: &str,
        rid: Option<String>,
    ) -> Result<UserItemDto, AppError> {
        let next_status = status.trim().to_ascii_uppercase();
        if next_status != "ACTIVE" && next_status != "DISABLED" {
            return Err(AppError::BadRequest {
                code: "VALIDATION_ERROR".to_owned(),
                message: "status 必须为 ACTIVE 或 DISABLED".to_owned(),
                request_id: rid,
            });
        }
        if id == actor_id && next_status == "DISABLED" {
            return Err(AppError::Conflict {
                code: "CANNOT_DISABLE_SELF".to_owned(),
                message: "不能禁用当前登录账号".to_owned(),
                request_id: rid,
            });
        }

        let before = UserRepository::find_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "用户不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        // 保护最后一个有效超级管理员（禁止禁用最后一个 ACTIVE 的 SUPER_ADMIN）
        if next_status == "DISABLED"
            && before.status == "ACTIVE"
            && let Some(sa_role) =
                UserRepository::find_super_admin_role(db)
                    .await
                    .map_err(|_| AppError::Internal {
                        request_id: rid.clone(),
                    })?
        {
            let roles_map = UserRepository::load_roles_for_users(db, &[id])
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?;
            let is_sa = roles_map
                .get(&id)
                .is_some_and(|list| list.iter().any(|r| r.id == sa_role.id));
            if is_sa {
                let active_sa_count = UserRepository::count_active_users_for_role(db, sa_role.id)
                    .await
                    .map_err(|_| AppError::Internal {
                        request_id: rid.clone(),
                    })?;
                can_remove_super_admin_assignment(true, active_sa_count)
                    .map_err(|e| e.to_app_error(rid.clone()))?;
            }
        }

        let after = UserRepository::update_status_and_bump_version(db, &before, &next_status)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let uid_str = id.to_string();
        AuditService::record(
            db,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "USER_STATUS_CHANGE",
                resource_type: "user",
                resource_id: Some(&uid_str),
                request_id: rid.as_deref(),
                before_data: Some(json!({ "status": before.status })),
                after_data: Some(json!({ "status": after.status })),
            },
        )
        .await;

        Self::get_by_id(db, id, rid).await
    }

    pub async fn assign_roles(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        role_ids: &[Uuid],
        rid: Option<String>,
    ) -> Result<UserItemDto, AppError> {
        let user = UserRepository::find_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "用户不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let roles_map = UserRepository::load_roles_for_users(db, &[id])
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let before_roles = roles_map.get(&id).cloned().unwrap_or_default();

        if let Some(sa_role) = UserRepository::find_super_admin_role(db)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
        {
            let had_sa = before_roles.iter().any(|r| r.id == sa_role.id);
            let keeps_sa = role_ids.contains(&sa_role.id);
            if had_sa && !keeps_sa {
                let active_sa_count = UserRepository::count_active_users_for_role(db, sa_role.id)
                    .await
                    .map_err(|_| AppError::Internal {
                        request_id: rid.clone(),
                    })?;
                can_remove_super_admin_assignment(user.status == "ACTIVE", active_sa_count)
                    .map_err(|e| e.to_app_error(rid.clone()))?;
            }
        }

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        UserRepository::replace_roles(&txn, id, role_ids, actor_id)
            .await
            .map_err(|_| AppError::BadRequest {
                code: "INVALID_ROLE".to_owned(),
                message: "包含无效的角色 ID".to_owned(),
                request_id: rid.clone(),
            })?;

        UserRepository::bump_permission_version(&txn, &user)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let before_codes: Vec<&str> = before_roles.iter().map(|r| r.role_code.as_str()).collect();
        let uid_str = id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "USER_ASSIGN_ROLES",
                resource_type: "user",
                resource_id: Some(&uid_str),
                request_id: rid.as_deref(),
                before_data: Some(json!({ "roles": before_codes })),
                after_data: Some(json!({ "roleIds": role_ids })),
            },
        )
        .await;

        txn.commit().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        Self::get_by_id(db, id, rid).await
    }
}
