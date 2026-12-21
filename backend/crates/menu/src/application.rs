//! nbs-menu Application Service（等价于 Java @Service）。

use chrono::{DateTime, Utc};
use nbs_app_core::entities::menus;
use nbs_audit::application::AuditService;
use nbs_audit::infrastructure::NewAuditLog;
use nbs_common::AppError;
use sea_orm::{DatabaseConnection, Set, TransactionTrait};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeSet;
use uuid::Uuid;

use crate::domain::{
    DEFAULT_MINIAPP_COMPONENT_KEYS, MenuNode, MenuPlatform, MenuRecord, MenuType, build_menu_tree,
};
use crate::infrastructure::MenuRepository;

pub const ADMIN_COMPONENT_WHITELIST: &[&str] = &[
    "admin.dashboard",
    "admin.dailies",
    "admin.reviews",
    "admin.imports",
    "admin.reports",
    "admin.users",
    "admin.roles",
    "admin.menus",
    "admin.dicts",
    "admin.audits",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuItemDto {
    pub menu_code: String,
    pub menu_name: String,
    pub menu_type: String,
    pub route_path: Option<String>,
    pub component_key: Option<String>,
    pub icon: Option<String>,
    pub sort_order: i32,
    pub is_tab: bool,
    pub tab_order: Option<i32>,
    pub permission_code: Option<String>,
    pub children: Vec<MenuItemDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeMenusResponse {
    pub platform: String,
    pub menu_version: i64,
    pub items: Vec<MenuItemDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuManageItemDto {
    pub id: Uuid,
    pub parent_id: Option<Uuid>,
    pub platform: String,
    pub menu_code: String,
    pub menu_name: String,
    pub menu_type: String,
    pub route_path: Option<String>,
    pub component_key: Option<String>,
    pub icon: Option<String>,
    pub permission_code: Option<String>,
    pub sort_order: i32,
    pub visible: bool,
    pub enabled: bool,
    pub is_tab: bool,
    pub tab_order: Option<i32>,
    pub menu_version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuManageListResponse {
    pub platform: String,
    pub menu_version: i64,
    pub items: Vec<MenuManageItemDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMenuCmd {
    pub platform: String,
    pub parent_id: Option<Uuid>,
    pub menu_code: String,
    pub menu_name: String,
    pub menu_type: String,
    pub route_path: Option<String>,
    pub component_key: Option<String>,
    pub icon: Option<String>,
    pub permission_code: Option<String>,
    pub sort_order: Option<i32>,
    pub visible: Option<bool>,
    pub enabled: Option<bool>,
    pub is_tab: Option<bool>,
    pub tab_order: Option<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMenuCmd {
    pub menu_name: Option<String>,
    pub route_path: Option<String>,
    pub component_key: Option<String>,
    pub icon: Option<String>,
    pub permission_code: Option<String>,
    pub sort_order: Option<i32>,
    pub visible: Option<bool>,
    pub enabled: Option<bool>,
    pub is_tab: Option<bool>,
    pub tab_order: Option<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SortMenuItemCmd {
    pub id: Uuid,
    pub sort_order: i32,
    pub parent_id: Option<Uuid>,
    pub is_tab: Option<bool>,
    pub tab_order: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SortMenusResponse {
    pub updated: usize,
    pub menu_version: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleMenusResponse {
    pub role_id: Uuid,
    pub menu_ids: Vec<Uuid>,
}

pub fn parse_platform(
    raw: Option<&str>,
    rid: Option<String>,
) -> Result<(MenuPlatform, &'static str), AppError> {
    match raw.unwrap_or("ADMIN").trim().to_ascii_uppercase().as_str() {
        "ADMIN" => Ok((MenuPlatform::Admin, "ADMIN")),
        "MINIAPP" => Ok((MenuPlatform::Miniapp, "MINIAPP")),
        _ => Err(AppError::BadRequest {
            code: "INVALID_PLATFORM".to_owned(),
            message: "platform 必须为 ADMIN 或 MINIAPP".to_owned(),
            request_id: rid,
        }),
    }
}

fn parse_menu_type(raw: &str) -> MenuType {
    match raw {
        "DIRECTORY" => MenuType::Directory,
        "MENU" => MenuType::Menu,
        "PAGE" => MenuType::Page,
        _ => MenuType::Action,
    }
}

fn normalize_opt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn to_manage_dto(m: menus::Model) -> MenuManageItemDto {
    MenuManageItemDto {
        id: m.id,
        parent_id: m.parent_id,
        platform: m.platform,
        menu_code: m.menu_code,
        menu_name: m.menu_name,
        menu_type: m.menu_type,
        route_path: m.route_path,
        component_key: m.component_key,
        icon: m.icon,
        permission_code: m.permission_code,
        sort_order: m.sort_order,
        visible: m.visible,
        enabled: m.enabled,
        is_tab: m.is_tab,
        tab_order: m.tab_order,
        menu_version: m.menu_version,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

fn map_node(node: MenuNode) -> MenuItemDto {
    let menu_type = match node.menu_type {
        MenuType::Directory => "DIRECTORY",
        MenuType::Menu => "MENU",
        MenuType::Page => "PAGE",
        MenuType::Action => "ACTION",
    }
    .to_owned();
    MenuItemDto {
        menu_code: node.menu_code,
        menu_name: node.menu_name,
        menu_type,
        route_path: node.route_path,
        component_key: node.component_key,
        icon: node.icon,
        sort_order: node.sort_order,
        is_tab: node.is_tab,
        tab_order: node.tab_order,
        permission_code: node.permission_code,
        children: node.children.into_iter().map(map_node).collect(),
    }
}

pub struct MenuService;

impl MenuService {
    pub async fn get_my_menus(
        db: &DatabaseConnection,
        user_id: Uuid,
        permissions: &BTreeSet<String>,
        platform_raw: Option<&str>,
        rid: Option<String>,
    ) -> Result<MeMenusResponse, AppError> {
        let (platform, platform_str) = parse_platform(platform_raw, rid.clone())?;
        let rows = MenuRepository::list_for_user(db, user_id, platform_str)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;

        let max_version = rows
            .iter()
            .map(|m| i64::from(m.menu_version))
            .max()
            .unwrap_or(1);

        let records: Vec<MenuRecord> = rows
            .into_iter()
            .map(|m| MenuRecord {
                id: m.id.to_string(),
                parent_id: m.parent_id.map(|p| p.to_string()),
                platform,
                menu_code: m.menu_code,
                menu_name: m.menu_name,
                menu_type: parse_menu_type(&m.menu_type),
                route_path: m.route_path,
                component_key: m.component_key,
                icon: m.icon,
                permission_code: m.permission_code,
                sort_order: m.sort_order,
                visible: m.visible,
                enabled: m.enabled,
                is_tab: m.is_tab,
                tab_order: m.tab_order,
            })
            .collect();

        let whitelist: BTreeSet<&str> = match platform {
            MenuPlatform::Admin => ADMIN_COMPONENT_WHITELIST.iter().copied().collect(),
            MenuPlatform::Miniapp => DEFAULT_MINIAPP_COMPONENT_KEYS.iter().copied().collect(),
        };

        let result = build_menu_tree(
            platform,
            max_version.max(0) as u64,
            &records,
            permissions,
            &whitelist,
        );
        if !result.rejected_entries.is_empty() {
            tracing::warn!(
                platform = platform_str,
                rejected = ?result.rejected_entries,
                "filtered out invalid or non-whitelisted menu entries"
            );
        }

        Ok(MeMenusResponse {
            platform: platform_str.to_owned(),
            menu_version: result.response.menu_version as i64,
            items: result.response.items.into_iter().map(map_node).collect(),
        })
    }

    pub async fn list_manage(
        db: &DatabaseConnection,
        platform_raw: Option<&str>,
        rid: Option<String>,
    ) -> Result<MenuManageListResponse, AppError> {
        let (_, platform_str) = parse_platform(platform_raw, rid.clone())?;
        let rows = MenuRepository::list_by_platform(db, platform_str)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;
        let menu_version = rows
            .iter()
            .map(|m| i64::from(m.menu_version))
            .max()
            .unwrap_or(1);
        Ok(MenuManageListResponse {
            platform: platform_str.to_owned(),
            menu_version,
            items: rows.into_iter().map(to_manage_dto).collect(),
        })
    }

    pub async fn create(
        db: &DatabaseConnection,
        actor_id: Uuid,
        cmd: CreateMenuCmd,
        rid: Option<String>,
    ) -> Result<MenuManageItemDto, AppError> {
        let (_, platform_str) = parse_platform(Some(&cmd.platform), rid.clone())?;
        let sort_order = cmd.sort_order.unwrap_or(10);
        let is_tab = cmd.is_tab.unwrap_or(false);
        let tab_order = if is_tab {
            Some(cmd.tab_order.unwrap_or(sort_order))
        } else {
            None
        };

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;
        let next_ver = MenuRepository::max_version_for_platform(&txn, platform_str)
            .await
            .unwrap_or(0)
            + 1;
        let menu_id = Uuid::new_v4();
        let now = Utc::now();

        let active = menus::ActiveModel {
            id: Set(menu_id),
            parent_id: Set(cmd.parent_id),
            platform: Set(platform_str.to_owned()),
            menu_code: Set(cmd.menu_code.trim().to_owned()),
            menu_name: Set(cmd.menu_name.trim().to_owned()),
            menu_type: Set(cmd.menu_type.trim().to_ascii_uppercase()),
            route_path: Set(normalize_opt(cmd.route_path.as_deref())),
            component_key: Set(normalize_opt(cmd.component_key.as_deref())),
            icon: Set(normalize_opt(cmd.icon.as_deref())),
            permission_code: Set(normalize_opt(cmd.permission_code.as_deref())),
            sort_order: Set(sort_order),
            visible: Set(cmd.visible.unwrap_or(true)),
            enabled: Set(cmd.enabled.unwrap_or(true)),
            is_tab: Set(is_tab),
            tab_order: Set(tab_order),
            menu_version: Set(next_ver),
            created_at: Set(now),
            updated_at: Set(now),
        };

        let created = match MenuRepository::insert(&txn, active).await {
            Ok(m) => m,
            Err(err) => {
                let _ = txn.rollback().await;
                let msg = err.to_string();
                if msg.contains("duplicate key") || msg.contains("unique") {
                    return Err(AppError::Conflict {
                        code: "MENU_CODE_EXISTS".to_owned(),
                        message: "同平台下菜单编码已存在".to_owned(),
                        request_id: rid,
                    });
                }
                return Err(AppError::BadRequest {
                    code: "MENU_VALIDATION_ERROR".to_owned(),
                    message: "菜单参数不符合约束（请检查类型、权限编码或 Tab 序号）".to_owned(),
                    request_id: rid,
                });
            }
        };

        let _ = MenuRepository::grant_to_super_admin(&txn, menu_id).await;

        let mid_str = menu_id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "MENU_CREATE",
                resource_type: "menu",
                resource_id: Some(&mid_str),
                request_id: rid.as_deref(),
                before_data: None,
                after_data: Some(
                    json!({ "platform": platform_str, "menuCode": created.menu_code, "menuName": created.menu_name }),
                ),
            },
        )
        .await;

        txn.commit()
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;

        Ok(to_manage_dto(created))
    }

    pub async fn update(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        cmd: UpdateMenuCmd,
        rid: Option<String>,
    ) -> Result<MenuManageItemDto, AppError> {
        let before = MenuRepository::find_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "菜单不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let sort_order = cmd.sort_order.unwrap_or(before.sort_order);
        let is_tab = cmd.is_tab.unwrap_or(before.is_tab);
        let tab_order = if is_tab {
            cmd.tab_order.or(before.tab_order).or(Some(sort_order))
        } else {
            None
        };

        let active = menus::ActiveModel {
            id: Set(id),
            menu_name: Set(
                normalize_opt(cmd.menu_name.as_deref()).unwrap_or_else(|| before.menu_name.clone())
            ),
            route_path: Set(cmd
                .route_path
                .and_then(|s| normalize_opt(Some(&s)))
                .or_else(|| before.route_path.clone())),
            component_key: Set(cmd
                .component_key
                .and_then(|s| normalize_opt(Some(&s)))
                .or_else(|| before.component_key.clone())),
            icon: Set(cmd
                .icon
                .and_then(|s| normalize_opt(Some(&s)))
                .or_else(|| before.icon.clone())),
            permission_code: Set(cmd
                .permission_code
                .and_then(|s| normalize_opt(Some(&s)))
                .or_else(|| before.permission_code.clone())),
            sort_order: Set(sort_order),
            visible: Set(cmd.visible.unwrap_or(before.visible)),
            enabled: Set(cmd.enabled.unwrap_or(before.enabled)),
            is_tab: Set(is_tab),
            tab_order: Set(tab_order),
            menu_version: Set(before.menu_version + 1),
            updated_at: Set(Utc::now()),
            ..Default::default()
        };

        let after = MenuRepository::update(db, active)
            .await
            .map_err(|_| AppError::BadRequest {
                code: "MENU_VALIDATION_ERROR".to_owned(),
                message: "更新菜单失败，请检查权限编码或 Tab 配置".to_owned(),
                request_id: rid.clone(),
            })?;

        let mid_str = id.to_string();
        AuditService::record(
            db,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "MENU_UPDATE",
                resource_type: "menu",
                resource_id: Some(&mid_str),
                request_id: rid.as_deref(),
                before_data: Some(
                    json!({ "menuName": before.menu_name, "sortOrder": before.sort_order, "enabled": before.enabled, "visible": before.visible, "isTab": before.is_tab }),
                ),
                after_data: Some(
                    json!({ "menuName": after.menu_name, "sortOrder": after.sort_order, "enabled": after.enabled, "visible": after.visible, "isTab": after.is_tab }),
                ),
            },
        )
        .await;

        Ok(to_manage_dto(after))
    }

    pub async fn update_status(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        enabled: bool,
        visible: Option<bool>,
        rid: Option<String>,
    ) -> Result<MenuManageItemDto, AppError> {
        let before = MenuRepository::find_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "菜单不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let active = menus::ActiveModel {
            id: Set(id),
            enabled: Set(enabled),
            visible: Set(visible.unwrap_or(before.visible)),
            menu_version: Set(before.menu_version + 1),
            updated_at: Set(Utc::now()),
            ..Default::default()
        };

        let after = MenuRepository::update(db, active)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let mid_str = id.to_string();
        AuditService::record(
            db,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "MENU_STATUS_CHANGE",
                resource_type: "menu",
                resource_id: Some(&mid_str),
                request_id: rid.as_deref(),
                before_data: Some(
                    json!({ "menuCode": before.menu_code, "enabled": before.enabled, "visible": before.visible }),
                ),
                after_data: Some(
                    json!({ "menuCode": after.menu_code, "enabled": after.enabled, "visible": after.visible }),
                ),
            },
        )
        .await;

        Ok(to_manage_dto(after))
    }

    pub async fn sort(
        db: &DatabaseConnection,
        actor_id: Uuid,
        items: &[SortMenuItemCmd],
        rid: Option<String>,
    ) -> Result<SortMenusResponse, AppError> {
        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;
        let mut max_ver: i64 = 1;
        let now = Utc::now();

        for item in items {
            if let Some(existing) =
                MenuRepository::find_by_id(&txn, item.id)
                    .await
                    .map_err(|_| AppError::Internal {
                        request_id: rid.clone(),
                    })?
            {
                let next_is_tab = item.is_tab.unwrap_or(existing.is_tab);
                let next_tab_order = if next_is_tab {
                    item.tab_order
                        .or(existing.tab_order)
                        .or(Some(item.sort_order))
                } else {
                    None
                };
                let active = menus::ActiveModel {
                    id: Set(existing.id),
                    sort_order: Set(item.sort_order),
                    parent_id: Set(item.parent_id.or(existing.parent_id)),
                    is_tab: Set(next_is_tab),
                    tab_order: Set(next_tab_order),
                    menu_version: Set(existing.menu_version + 1),
                    updated_at: Set(now),
                    ..Default::default()
                };
                let updated =
                    MenuRepository::update(&txn, active)
                        .await
                        .map_err(|_| AppError::Internal {
                            request_id: rid.clone(),
                        })?;
                if i64::from(updated.menu_version) > max_ver {
                    max_ver = i64::from(updated.menu_version);
                }
            }
        }

        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "MENU_SORT",
                resource_type: "menu",
                resource_id: None,
                request_id: rid.as_deref(),
                before_data: None,
                after_data: Some(json!({ "count": items.len(), "menuVersion": max_ver })),
            },
        )
        .await;

        txn.commit()
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;

        Ok(SortMenusResponse {
            updated: items.len(),
            menu_version: max_ver,
        })
    }

    pub async fn delete(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        rid: Option<String>,
    ) -> Result<(), AppError> {
        let before = MenuRepository::find_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "菜单不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        MenuRepository::delete_by_id(db, id)
            .await
            .map_err(|_| AppError::Conflict {
                code: "MENU_DELETE_FAILED".to_owned(),
                message: "无法删除该菜单（可能仍存在子菜单）".to_owned(),
                request_id: rid.clone(),
            })?;

        let mid_str = id.to_string();
        AuditService::record(
            db,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "MENU_DELETE",
                resource_type: "menu",
                resource_id: Some(&mid_str),
                request_id: rid.as_deref(),
                before_data: Some(
                    json!({ "platform": before.platform, "menuCode": before.menu_code, "menuName": before.menu_name }),
                ),
                after_data: None,
            },
        )
        .await;

        Ok(())
    }

    pub async fn get_role_menu_ids(
        db: &DatabaseConnection,
        role_id: Uuid,
        rid: Option<String>,
    ) -> Result<RoleMenusResponse, AppError> {
        MenuRepository::find_role_by_id(db, role_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "角色不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let menu_ids = MenuRepository::list_role_menu_ids(db, role_id)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;

        Ok(RoleMenusResponse { role_id, menu_ids })
    }

    pub async fn set_role_menus(
        db: &DatabaseConnection,
        actor_id: Uuid,
        role_id: Uuid,
        menu_ids: &[Uuid],
        rid: Option<String>,
    ) -> Result<RoleMenusResponse, AppError> {
        let role = MenuRepository::find_role_by_id(db, role_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "角色不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let dedup_set: BTreeSet<Uuid> = menu_ids.iter().copied().collect();
        let dedup_ids: Vec<Uuid> = dedup_set.iter().copied().collect();

        if !dedup_ids.is_empty() {
            let existing_count = MenuRepository::count_existing_menus(db, &dedup_ids)
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?;
            if existing_count != dedup_ids.len() as u64 {
                return Err(AppError::BadRequest {
                    code: "INVALID_MENU_IDS".to_owned(),
                    message: "包含不存在的菜单 ID".to_owned(),
                    request_id: rid,
                });
            }
        }

        let before_ids = MenuRepository::list_role_menu_ids(db, role_id)
            .await
            .unwrap_or_default();

        let affected_ids: Vec<Uuid> = before_ids
            .iter()
            .copied()
            .chain(dedup_ids.iter().copied())
            .collect::<BTreeSet<Uuid>>()
            .into_iter()
            .collect();

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        MenuRepository::replace_role_menus(&txn, role_id, &dedup_ids)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        MenuRepository::bump_menu_versions(&txn, &affected_ids)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let rid_str = role_id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "ROLE_SET_MENUS",
                resource_type: "role",
                resource_id: Some(&rid_str),
                request_id: rid.as_deref(),
                before_data: Some(json!({
                    "roleCode": role.role_code,
                    "menuIds": before_ids,
                })),
                after_data: Some(json!({
                    "roleCode": role.role_code,
                    "menuIds": dedup_ids,
                })),
            },
        )
        .await;

        txn.commit().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        Self::get_role_menu_ids(db, role_id, rid).await
    }
}
