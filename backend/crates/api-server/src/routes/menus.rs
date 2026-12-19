use axum::Json;
use axum::extract::{Path, Query, State};
use chrono::{DateTime, Utc};
use http::StatusCode;
use nbs_common::AppError;
use nbs_menu::domain::MenuPlatform;
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement, TransactionTrait, Value};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::write_audit_log;
use crate::routes::me::{PlatformQuery, parse_platform};
use crate::security::AuthUser;
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuManageItem {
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuManageListResponse {
    pub platform: String,
    pub menu_version: i64,
    pub items: Vec<MenuManageItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMenuRequest {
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
pub struct UpdateMenuRequest {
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
pub struct UpdateMenuStatusRequest {
    pub enabled: bool,
    pub visible: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SortMenuItem {
    pub id: Uuid,
    pub sort_order: i32,
    pub parent_id: Option<Uuid>,
    pub is_tab: Option<bool>,
    pub tab_order: Option<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SortMenusRequest {
    pub items: Vec<SortMenuItem>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SortMenusResponse {
    pub updated: usize,
    pub menu_version: i64,
}

async fn load_menu_item(
    db: &sea_orm::DatabaseConnection,
    id: Uuid,
    rid: Option<String>,
) -> Result<MenuManageItem, AppError> {
    let r = db
        .query_one(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT id, parent_id, platform, menu_code, menu_name, menu_type, route_path, \
             component_key, icon, permission_code, sort_order, visible, enabled, is_tab, \
             tab_order, menu_version, created_at, updated_at FROM menus WHERE id = $1",
            vec![Value::Uuid(Some(Box::new(id)))],
        ))
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?
        .ok_or_else(|| AppError::NotFound {
            message: "菜单不存在".to_owned(),
            request_id: rid.clone(),
        })?;

    Ok(MenuManageItem {
        id: r.try_get("", "id").unwrap_or(id),
        parent_id: r.try_get("", "parent_id").ok().flatten(),
        platform: r.try_get("", "platform").unwrap_or_default(),
        menu_code: r.try_get("", "menu_code").unwrap_or_default(),
        menu_name: r.try_get("", "menu_name").unwrap_or_default(),
        menu_type: r.try_get("", "menu_type").unwrap_or_default(),
        route_path: r.try_get("", "route_path").ok().flatten(),
        component_key: r.try_get("", "component_key").ok().flatten(),
        icon: r.try_get("", "icon").ok().flatten(),
        permission_code: r.try_get("", "permission_code").ok().flatten(),
        sort_order: r.try_get("", "sort_order").unwrap_or(0),
        visible: r.try_get("", "visible").unwrap_or(true),
        enabled: r.try_get("", "enabled").unwrap_or(true),
        is_tab: r.try_get("", "is_tab").unwrap_or(false),
        tab_order: r.try_get("", "tab_order").ok().flatten(),
        menu_version: r.try_get("", "menu_version").unwrap_or(1),
        created_at: r
            .try_get("", "created_at")
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?,
        updated_at: r
            .try_get("", "updated_at")
            .map_err(|_| AppError::Internal { request_id: rid })?,
    })
}

pub async fn list_menus(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<PlatformQuery>,
) -> Result<Json<MenuManageListResponse>, AppError> {
    auth_user.require_permission("system:menu:list")?;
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
            "SELECT id, parent_id, platform, menu_code, menu_name, menu_type, route_path, \
             component_key, icon, permission_code, sort_order, visible, enabled, is_tab, \
             tab_order, menu_version, created_at, updated_at FROM menus \
             WHERE platform = $1 ORDER BY sort_order ASC, menu_code ASC",
            vec![Value::String(Some(Box::new(platform_str.to_owned())))],
        ))
        .await
        .map_err(|_| AppError::Internal { request_id: rid })?;

    let mut max_version: i64 = 1;
    let mut items = Vec::with_capacity(rows.len());
    for r in rows {
        let mv: i32 = r.try_get("", "menu_version").unwrap_or(1);
        if i64::from(mv) > max_version {
            max_version = i64::from(mv);
        }
        if let (Ok(id), Ok(created_at), Ok(updated_at)) = (
            r.try_get::<Uuid>("", "id"),
            r.try_get::<DateTime<Utc>>("", "created_at"),
            r.try_get::<DateTime<Utc>>("", "updated_at"),
        ) {
            items.push(MenuManageItem {
                id,
                parent_id: r.try_get("", "parent_id").ok().flatten(),
                platform: r.try_get("", "platform").unwrap_or_default(),
                menu_code: r.try_get("", "menu_code").unwrap_or_default(),
                menu_name: r.try_get("", "menu_name").unwrap_or_default(),
                menu_type: r.try_get("", "menu_type").unwrap_or_default(),
                route_path: r.try_get("", "route_path").ok().flatten(),
                component_key: r.try_get("", "component_key").ok().flatten(),
                icon: r.try_get("", "icon").ok().flatten(),
                permission_code: r.try_get("", "permission_code").ok().flatten(),
                sort_order: r.try_get("", "sort_order").unwrap_or(0),
                visible: r.try_get("", "visible").unwrap_or(true),
                enabled: r.try_get("", "enabled").unwrap_or(true),
                is_tab: r.try_get("", "is_tab").unwrap_or(false),
                tab_order: r.try_get("", "tab_order").ok().flatten(),
                menu_version: mv,
                created_at,
                updated_at,
            });
        }
    }

    Ok(Json(MenuManageListResponse {
        platform: platform_str.to_owned(),
        menu_version: max_version,
        items,
    }))
}

pub async fn create_menu(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(body): Json<CreateMenuRequest>,
) -> Result<Json<MenuManageItem>, AppError> {
    auth_user.require_permission("system:menu:create")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let platform = parse_platform(Some(&body.platform), rid.clone())?;
    let platform_str = match platform {
        MenuPlatform::Admin => "ADMIN",
        MenuPlatform::Miniapp => "MINIAPP",
    };

    let is_tab = body.is_tab.unwrap_or(false);
    let tab_order = if is_tab {
        Some(body.tab_order.unwrap_or(body.sort_order.unwrap_or(1)))
    } else {
        None
    };

    let menu_id = Uuid::new_v4();
    let txn = db.begin().await.map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let res = txn
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO menus (id, parent_id, platform, menu_code, menu_name, menu_type, \
             route_path, component_key, icon, permission_code, sort_order, visible, enabled, \
             is_tab, tab_order, menu_version) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, \
               COALESCE((SELECT MAX(menu_version) FROM menus WHERE platform = $3), 0) + 1)",
            vec![
                Value::Uuid(Some(Box::new(menu_id))),
                Value::Uuid(body.parent_id.map(Box::new)),
                Value::String(Some(Box::new(platform_str.to_owned()))),
                Value::String(Some(Box::new(body.menu_code.trim().to_owned()))),
                Value::String(Some(Box::new(body.menu_name.trim().to_owned()))),
                Value::String(Some(Box::new(body.menu_type.trim().to_ascii_uppercase()))),
                Value::String(
                    body.route_path
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|s| Box::new(s.to_owned())),
                ),
                Value::String(
                    body.component_key
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|s| Box::new(s.to_owned())),
                ),
                Value::String(
                    body.icon
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|s| Box::new(s.to_owned())),
                ),
                Value::String(
                    body.permission_code
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|s| Box::new(s.to_owned())),
                ),
                Value::Int(Some(body.sort_order.unwrap_or(10))),
                Value::Bool(Some(body.visible.unwrap_or(true))),
                Value::Bool(Some(body.enabled.unwrap_or(true))),
                Value::Bool(Some(is_tab)),
                Value::Int(tab_order),
            ],
        ))
        .await;

    if let Err(err) = res {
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
            message: "菜单参数不符合数据库约束（请检查类型、权限编码或 Tab 序号）".to_owned(),
            request_id: rid,
        });
    }

    // 默认给 SUPER_ADMIN 授权可见性
    let _ = txn
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO role_menus (role_id, menu_id) \
             SELECT id, $1 FROM roles WHERE role_code = 'SUPER_ADMIN' ON CONFLICT DO NOTHING",
            vec![Value::Uuid(Some(Box::new(menu_id)))],
        ))
        .await;

    write_audit_log(
        &txn,
        Some(auth_user.id),
        "MENU_CREATE",
        "menu",
        Some(&menu_id.to_string()),
        rid.as_deref(),
        None,
        Some(json!({ "platform": platform_str, "menuCode": body.menu_code, "menuName": body.menu_name })),
    )
    .await;

    txn.commit().await.map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    Ok(Json(load_menu_item(db, menu_id, rid).await?))
}

pub async fn update_menu(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateMenuRequest>,
) -> Result<Json<MenuManageItem>, AppError> {
    auth_user.require_permission("system:menu:update")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let before = load_menu_item(db, id, rid.clone()).await?;
    let is_tab = body.is_tab.unwrap_or(before.is_tab);
    let tab_order = if is_tab {
        body.tab_order
            .or(before.tab_order)
            .or(body.sort_order)
            .or(Some(before.sort_order))
    } else {
        None
    };

    db.execute(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        "UPDATE menus SET menu_name = $1, route_path = $2, component_key = $3, icon = $4, \
         permission_code = $5, sort_order = $6, visible = $7, enabled = $8, is_tab = $9, \
         tab_order = $10, menu_version = menu_version + 1, updated_at = NOW() WHERE id = $11",
        vec![
            Value::String(Some(Box::new(
                body.menu_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&before.menu_name)
                    .to_owned(),
            ))),
            Value::String(
                body.route_path
                    .or(before.route_path.clone())
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty())
                    .map(Box::new),
            ),
            Value::String(
                body.component_key
                    .or(before.component_key.clone())
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty())
                    .map(Box::new),
            ),
            Value::String(
                body.icon
                    .or(before.icon.clone())
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty())
                    .map(Box::new),
            ),
            Value::String(
                body.permission_code
                    .or(before.permission_code.clone())
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty())
                    .map(Box::new),
            ),
            Value::Int(Some(body.sort_order.unwrap_or(before.sort_order))),
            Value::Bool(Some(body.visible.unwrap_or(before.visible))),
            Value::Bool(Some(body.enabled.unwrap_or(before.enabled))),
            Value::Bool(Some(is_tab)),
            Value::Int(tab_order),
            Value::Uuid(Some(Box::new(id))),
        ],
    ))
    .await
    .map_err(|_| AppError::BadRequest {
        code: "MENU_VALIDATION_ERROR".to_owned(),
        message: "更新菜单失败，请检查权限编码或 Tab 配置".to_owned(),
        request_id: rid.clone(),
    })?;

    let after = load_menu_item(db, id, rid.clone()).await?;
    write_audit_log(
        db,
        Some(auth_user.id),
        "MENU_UPDATE",
        "menu",
        Some(&id.to_string()),
        rid.as_deref(),
        Some(json!({ "menuName": before.menu_name, "sortOrder": before.sort_order, "enabled": before.enabled, "visible": before.visible, "isTab": before.is_tab })),
        Some(json!({ "menuName": after.menu_name, "sortOrder": after.sort_order, "enabled": after.enabled, "visible": after.visible, "isTab": after.is_tab })),
    )
    .await;

    Ok(Json(after))
}

pub async fn update_menu_status(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateMenuStatusRequest>,
) -> Result<Json<MenuManageItem>, AppError> {
    auth_user.require_permission("system:menu:update")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let before = load_menu_item(db, id, rid.clone()).await?;
    let next_visible = body.visible.unwrap_or(before.visible);

    db.execute(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        "UPDATE menus SET enabled = $1, visible = $2, menu_version = menu_version + 1, updated_at = NOW() \
         WHERE id = $3",
        vec![
            Value::Bool(Some(body.enabled)),
            Value::Bool(Some(next_visible)),
            Value::Uuid(Some(Box::new(id))),
        ],
    ))
    .await
    .map_err(|_| AppError::Internal { request_id: rid.clone() })?;

    let after = load_menu_item(db, id, rid.clone()).await?;
    write_audit_log(
        db,
        Some(auth_user.id),
        "MENU_STATUS_CHANGE",
        "menu",
        Some(&id.to_string()),
        rid.as_deref(),
        Some(json!({ "menuCode": before.menu_code, "enabled": before.enabled, "visible": before.visible })),
        Some(json!({ "menuCode": after.menu_code, "enabled": after.enabled, "visible": after.visible })),
    )
    .await;

    Ok(Json(after))
}

pub async fn sort_menus(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(body): Json<SortMenusRequest>,
) -> Result<Json<SortMenusResponse>, AppError> {
    auth_user.require_permission("system:menu:sort")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let txn = db.begin().await.map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let mut max_version: i64 = 1;
    for item in &body.items {
        let row = txn
            .query_one(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "UPDATE menus SET sort_order = $1, parent_id = COALESCE($2, parent_id), \
                 is_tab = COALESCE($3, is_tab), \
                 tab_order = CASE WHEN COALESCE($3, is_tab) THEN COALESCE($4, tab_order, $1) ELSE NULL END, \
                 menu_version = menu_version + 1, updated_at = NOW() \
                 WHERE id = $5 RETURNING menu_version",
                vec![
                    Value::Int(Some(item.sort_order)),
                    Value::Uuid(item.parent_id.map(Box::new)),
                    Value::Bool(item.is_tab),
                    Value::Int(item.tab_order),
                    Value::Uuid(Some(Box::new(item.id))),
                ],
            ))
            .await
            .map_err(|_| AppError::Internal { request_id: rid.clone() })?;

        if let Some(r) = row {
            let v: i32 = r.try_get("", "menu_version").unwrap_or(1);
            if i64::from(v) > max_version {
                max_version = i64::from(v);
            }
        }
    }

    write_audit_log(
        &txn,
        Some(auth_user.id),
        "MENU_SORT",
        "menu",
        None,
        rid.as_deref(),
        None,
        Some(json!({ "count": body.items.len(), "menuVersion": max_version })),
    )
    .await;

    txn.commit()
        .await
        .map_err(|_| AppError::Internal { request_id: rid })?;

    Ok(Json(SortMenusResponse {
        updated: body.items.len(),
        menu_version: max_version,
    }))
}

pub async fn delete_menu(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    auth_user.require_permission("system:menu:delete")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let before = load_menu_item(db, id, rid.clone()).await?;
    db.execute(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        "DELETE FROM menus WHERE id = $1",
        vec![Value::Uuid(Some(Box::new(id)))],
    ))
    .await
    .map_err(|_| AppError::Conflict {
        code: "MENU_DELETE_FAILED".to_owned(),
        message: "无法删除该菜单（可能仍存在子菜单）".to_owned(),
        request_id: rid.clone(),
    })?;

    write_audit_log(
        db,
        Some(auth_user.id),
        "MENU_DELETE",
        "menu",
        Some(&id.to_string()),
        rid.as_deref(),
        Some(json!({ "platform": before.platform, "menuCode": before.menu_code, "menuName": before.menu_name })),
        None,
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}
