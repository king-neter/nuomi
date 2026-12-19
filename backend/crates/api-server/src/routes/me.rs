use axum::Json;
use axum::extract::{Query, State};
use nbs_common::AppError;
use nbs_menu::domain::{
    DEFAULT_MINIAPP_COMPONENT_KEYS, MenuPlatform, MenuRecord, MenuType, build_menu_tree,
};
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement, Value};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use uuid::Uuid;

use crate::security::AuthUser;
use crate::state::AppState;

const ADMIN_COMPONENT_WHITELIST: &[&str] = &[
    "admin.dashboard",
    "admin.dailies",
    "admin.reviews",
    "admin.reports",
    "admin.users",
    "admin.roles",
    "admin.menus",
    "admin.audits",
];

#[derive(Debug, Deserialize)]
pub struct PlatformQuery {
    pub platform: Option<String>,
}

#[derive(Debug, Serialize)]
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeMenusResponse {
    pub platform: String,
    pub menu_version: i64,
    pub items: Vec<MenuItemDto>,
}

pub fn parse_platform(
    raw: Option<&str>,
    request_id: Option<String>,
) -> Result<MenuPlatform, AppError> {
    match raw.unwrap_or("ADMIN").trim().to_ascii_uppercase().as_str() {
        "ADMIN" => Ok(MenuPlatform::Admin),
        "MINIAPP" => Ok(MenuPlatform::Miniapp),
        _ => Err(AppError::BadRequest {
            code: "INVALID_PLATFORM".to_owned(),
            message: "platform 必须为 ADMIN 或 MINIAPP".to_owned(),
            request_id,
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

fn map_node(node: nbs_menu::domain::MenuNode) -> MenuItemDto {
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

pub async fn get_my_menus(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<PlatformQuery>,
) -> Result<Json<MeMenusResponse>, AppError> {
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;
    let platform = parse_platform(query.platform.as_deref(), rid.clone())?;
    let platform_str = match platform {
        MenuPlatform::Admin => "ADMIN",
        MenuPlatform::Miniapp => "MINIAPP",
    };

    let rows = db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT DISTINCT m.id, m.parent_id, m.platform, m.menu_code, m.menu_name, \
             m.menu_type, m.route_path, m.component_key, m.icon, m.permission_code, \
             m.sort_order, m.visible, m.enabled, m.is_tab, m.tab_order, m.menu_version \
             FROM menus m \
             JOIN role_menus rm ON rm.menu_id = m.id \
             JOIN user_roles ur ON ur.role_id = rm.role_id \
             JOIN roles r ON r.id = ur.role_id AND r.status = 'ACTIVE' \
             WHERE ur.user_id = $1 AND m.platform = $2 \
             ORDER BY m.sort_order ASC, m.menu_code ASC",
            vec![
                Value::Uuid(Some(Box::new(auth_user.id))),
                Value::String(Some(Box::new(platform_str.to_owned()))),
            ],
        ))
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to load user menus");
            AppError::Internal { request_id: rid }
        })?;

    let mut max_version: i64 = 1;
    let mut records = Vec::with_capacity(rows.len());
    for row in rows {
        let id: Uuid = match row.try_get("", "id") {
            Ok(v) => v,
            Err(_) => continue,
        };
        let parent_id: Option<Uuid> = row.try_get("", "parent_id").ok().flatten();
        let mv: i32 = row.try_get("", "menu_version").unwrap_or(1);
        if i64::from(mv) > max_version {
            max_version = i64::from(mv);
        }
        records.push(MenuRecord {
            id: id.to_string(),
            parent_id: parent_id.map(|p| p.to_string()),
            platform,
            menu_code: row.try_get("", "menu_code").unwrap_or_default(),
            menu_name: row.try_get("", "menu_name").unwrap_or_default(),
            menu_type: parse_menu_type(
                row.try_get::<String>("", "menu_type")
                    .unwrap_or_default()
                    .as_str(),
            ),
            route_path: row.try_get("", "route_path").ok().flatten(),
            component_key: row.try_get("", "component_key").ok().flatten(),
            icon: row.try_get("", "icon").ok().flatten(),
            permission_code: row.try_get("", "permission_code").ok().flatten(),
            sort_order: row.try_get("", "sort_order").unwrap_or(0),
            visible: row.try_get("", "visible").unwrap_or(false),
            enabled: row.try_get("", "enabled").unwrap_or(false),
            is_tab: row.try_get("", "is_tab").unwrap_or(false),
            tab_order: row.try_get("", "tab_order").ok().flatten(),
        });
    }

    let whitelist: BTreeSet<&str> = match platform {
        MenuPlatform::Admin => ADMIN_COMPONENT_WHITELIST.iter().copied().collect(),
        MenuPlatform::Miniapp => DEFAULT_MINIAPP_COMPONENT_KEYS.iter().copied().collect(),
    };

    let result = build_menu_tree(
        platform,
        max_version.max(0) as u64,
        &records,
        &auth_user.permissions,
        &whitelist,
    );
    if !result.rejected_entries.is_empty() {
        tracing::warn!(
            platform = platform_str,
            rejected = ?result.rejected_entries,
            "some menu entries were filtered out by whitelist or validation"
        );
    }

    Ok(Json(MeMenusResponse {
        platform: platform_str.to_owned(),
        menu_version: result.response.menu_version as i64,
        items: result.response.items.into_iter().map(map_node).collect(),
    }))
}
