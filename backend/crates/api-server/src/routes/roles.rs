//! 角色与权限路由（`/roles*`、`/permissions`）。
//! 覆盖角色 CRUD、复制、成员查询、权限矩阵、数据范围（拒绝 `CUSTOM`）与角色菜单可见性配置。

use axum::Json;
use axum::extract::{Path, State};
use http::StatusCode;
use nbs_common::AppError;
use nbs_menu::application::{MenuService, RoleMenusResponse};
use nbs_rbac::application::{
    CopyRoleCmd, CreateRoleCmd, PermissionListResponse, RbacService, RoleDataScopesResponse,
    RoleItemDto, RoleListResponse, RolePermissionsResponse, RoleUserBriefDto, SetDataScopeItem,
    UpdateRoleCmd,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::security::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetRolePermissionsRequest {
    pub permission_codes: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetRoleDataScopesRequest {
    pub scopes: Vec<SetDataScopeItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetRoleMenusRequest {
    pub menu_ids: Vec<Uuid>,
}

pub async fn list_roles(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> Result<Json<RoleListResponse>, AppError> {
    auth_user.require_any_permission(&["system:role:list", "system:user:assign-role"])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        RbacService::list_roles(db, auth_user.request_id).await?,
    ))
}

pub async fn create_role(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(body): Json<CreateRoleCmd>,
) -> Result<Json<RoleItemDto>, AppError> {
    auth_user.require_permission("system:role:create")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let item = RbacService::create_role(db, auth_user.id, body, auth_user.request_id).await?;
    Ok(Json(item))
}

pub async fn copy_role(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<CopyRoleCmd>,
) -> Result<Json<RoleItemDto>, AppError> {
    auth_user.require_permission("system:role:create")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let item = RbacService::copy_role(db, auth_user.id, id, body, auth_user.request_id).await?;
    Ok(Json(item))
}

pub async fn update_role(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateRoleCmd>,
) -> Result<Json<RoleItemDto>, AppError> {
    auth_user.require_permission("system:role:update")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let item = RbacService::update_role(db, auth_user.id, id, body, auth_user.request_id).await?;
    Ok(Json(item))
}

pub async fn delete_role(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    auth_user.require_permission("system:role:delete")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    RbacService::delete_role(db, auth_user.id, id, auth_user.request_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_role_users(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<RoleUserBriefDto>>, AppError> {
    auth_user.require_permission("system:role:list")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        RbacService::list_role_users(db, id, auth_user.request_id).await?,
    ))
}

pub async fn get_role_data_scopes(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<RoleDataScopesResponse>, AppError> {
    auth_user.require_any_permission(&["system:role:list", "system:role:assign-permission"])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        RbacService::get_role_data_scopes(db, id, auth_user.request_id).await?,
    ))
}

pub async fn set_role_data_scopes(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<SetRoleDataScopesRequest>,
) -> Result<Json<RoleDataScopesResponse>, AppError> {
    auth_user.require_permission("system:role:assign-permission")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        RbacService::set_role_data_scopes(db, auth_user.id, id, &body.scopes, auth_user.request_id)
            .await?,
    ))
}

pub async fn get_role_menus(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<RoleMenusResponse>, AppError> {
    auth_user.require_any_permission(&["system:role:list", "system:menu:list"])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        MenuService::get_role_menu_ids(db, id, auth_user.request_id).await?,
    ))
}

pub async fn set_role_menus(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<SetRoleMenusRequest>,
) -> Result<Json<RoleMenusResponse>, AppError> {
    auth_user.require_permission("system:role:assign-permission")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        MenuService::set_role_menus(db, auth_user.id, id, &body.menu_ids, auth_user.request_id)
            .await?,
    ))
}

pub async fn get_role_permissions(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<RolePermissionsResponse>, AppError> {
    auth_user.require_any_permission(&["system:role:assign-permission", "system:role:list"])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        RbacService::get_role_permissions(db, id, auth_user.request_id).await?,
    ))
}

pub async fn set_role_permissions(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<SetRolePermissionsRequest>,
) -> Result<Json<RolePermissionsResponse>, AppError> {
    auth_user.require_permission("system:role:assign-permission")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let res = RbacService::set_role_permissions(
        db,
        auth_user.id,
        id,
        &body.permission_codes,
        auth_user.request_id,
    )
    .await?;
    Ok(Json(res))
}

pub async fn list_permissions(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> Result<Json<PermissionListResponse>, AppError> {
    auth_user
        .require_any_permission(&["system:permission:list", "system:role:assign-permission"])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        RbacService::list_permissions(db, auth_user.request_id).await?,
    ))
}
