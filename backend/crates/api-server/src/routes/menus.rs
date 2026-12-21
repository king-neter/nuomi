//! 双端菜单管理路由（`GET/POST /menus`、`PUT /menus/sort`、`PUT/DELETE /menus/{id}`、`PUT /menus/{id}/status`）。
//! 支持 `ADMIN` 与 `MINIAPP` 两套菜单配置，严格校验本地组件白名单。

use axum::Json;
use axum::extract::{Path, Query, State};
use http::StatusCode;
use nbs_common::AppError;
use nbs_menu::application::{
    CreateMenuCmd, MenuManageItemDto, MenuManageListResponse, MenuService, SortMenuItemCmd,
    SortMenusResponse, UpdateMenuCmd,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::routes::me::PlatformQuery;
use crate::security::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMenuStatusRequest {
    pub enabled: bool,
    pub visible: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SortMenusRequest {
    pub items: Vec<SortMenuItemCmd>,
}

pub async fn list_menus(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<PlatformQuery>,
) -> Result<Json<MenuManageListResponse>, AppError> {
    auth_user.require_permission("system:menu:list")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        MenuService::list_manage(db, query.platform.as_deref(), auth_user.request_id).await?,
    ))
}

pub async fn create_menu(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(body): Json<CreateMenuCmd>,
) -> Result<Json<MenuManageItemDto>, AppError> {
    auth_user.require_permission("system:menu:create")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        MenuService::create(db, auth_user.id, body, auth_user.request_id).await?,
    ))
}

pub async fn update_menu(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateMenuCmd>,
) -> Result<Json<MenuManageItemDto>, AppError> {
    auth_user.require_permission("system:menu:update")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        MenuService::update(db, auth_user.id, id, body, auth_user.request_id).await?,
    ))
}

pub async fn update_menu_status(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateMenuStatusRequest>,
) -> Result<Json<MenuManageItemDto>, AppError> {
    auth_user.require_permission("system:menu:update")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        MenuService::update_status(
            db,
            auth_user.id,
            id,
            body.enabled,
            body.visible,
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn sort_menus(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(body): Json<SortMenusRequest>,
) -> Result<Json<SortMenusResponse>, AppError> {
    auth_user.require_permission("system:menu:sort")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        MenuService::sort(db, auth_user.id, &body.items, auth_user.request_id).await?,
    ))
}

pub async fn delete_menu(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    auth_user.require_permission("system:menu:delete")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    MenuService::delete(db, auth_user.id, id, auth_user.request_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
