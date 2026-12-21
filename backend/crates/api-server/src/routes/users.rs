//! 用户管理路由（`GET/POST /users`、`PUT /users/{id}`、`PUT /users/{id}/status`、`PUT /users/{id}/roles`）。
//! 业务逻辑委托给 `nbs_user::application::UserService`。

use axum::Json;
use axum::extract::{Path, Query, State};
use nbs_common::AppError;
use nbs_user::application::{
    CreateUserCmd, UpdateUserCmd, UserItemDto, UserListResponse, UserService,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::security::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserListQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub keyword: Option<String>,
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

pub async fn list_users(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<UserListQuery>,
) -> Result<Json<UserListResponse>, AppError> {
    auth_user.require_permission("system:user:list")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let res = UserService::list_page(
        db,
        query.keyword.as_deref(),
        query.page.unwrap_or(1),
        query.page_size.unwrap_or(20),
        auth_user.request_id,
    )
    .await?;
    Ok(Json(res))
}

pub async fn create_user(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(body): Json<CreateUserCmd>,
) -> Result<Json<UserItemDto>, AppError> {
    auth_user.require_permission("system:user:create")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let item = UserService::create(db, auth_user.id, body, auth_user.request_id).await?;
    Ok(Json(item))
}

pub async fn update_user(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateUserCmd>,
) -> Result<Json<UserItemDto>, AppError> {
    auth_user.require_permission("system:user:update")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let item = UserService::update(db, auth_user.id, id, body, auth_user.request_id).await?;
    Ok(Json(item))
}

pub async fn update_user_status(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateUserStatusRequest>,
) -> Result<Json<UserItemDto>, AppError> {
    auth_user.require_permission("system:user:disable")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let item = UserService::update_status(db, auth_user.id, id, &body.status, auth_user.request_id)
        .await?;
    Ok(Json(item))
}

pub async fn assign_user_roles(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<AssignRolesRequest>,
) -> Result<Json<UserItemDto>, AppError> {
    auth_user.require_permission("system:user:assign-role")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let item =
        UserService::assign_roles(db, auth_user.id, id, &body.role_ids, auth_user.request_id)
            .await?;
    Ok(Json(item))
}
