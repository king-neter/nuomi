//! 数据字典管理路由（`/dicts/types*`、`/dicts/items*`、`/dicts/data/{dictCode}`）。
//! 维护字典类型与字典项（如 `yes_no`：`是=1`、`否=0`），业务逻辑委托给 `nbs_dict::application::DictService`。

use axum::Json;
use axum::extract::{Path, Query, State};
use http::StatusCode;
use nbs_common::AppError;
use nbs_dict::application::{
    CreateDictItemCmd, CreateDictTypeCmd, DictDataResponse, DictItemDto, DictItemListResponse,
    DictService, DictTypeDto, DictTypeListResponse, UpdateDictItemCmd, UpdateDictTypeCmd,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::security::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct DictTypeListQuery {
    pub keyword: Option<String>,
    pub status: Option<String>,
}

pub async fn list_dict_types(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<DictTypeListQuery>,
) -> Result<Json<DictTypeListResponse>, AppError> {
    auth_user.require_permission("system:dict:list")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        DictService::list_types(
            db,
            query.keyword.as_deref(),
            query.status.as_deref(),
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn create_dict_type(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(body): Json<CreateDictTypeCmd>,
) -> Result<(StatusCode, Json<DictTypeDto>), AppError> {
    auth_user.require_permission("system:dict:create")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let created = DictService::create_type(db, auth_user.id, body, auth_user.request_id).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_dict_type(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateDictTypeCmd>,
) -> Result<Json<DictTypeDto>, AppError> {
    auth_user.require_permission("system:dict:update")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        DictService::update_type(db, auth_user.id, id, body, auth_user.request_id).await?,
    ))
}

pub async fn delete_dict_type(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    auth_user.require_permission("system:dict:delete")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    DictService::delete_type(db, auth_user.id, id, auth_user.request_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_dict_items(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(type_id): Path<Uuid>,
) -> Result<Json<DictItemListResponse>, AppError> {
    auth_user.require_permission("system:dict:list")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        DictService::list_items(db, type_id, auth_user.request_id).await?,
    ))
}

pub async fn create_dict_item(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(type_id): Path<Uuid>,
    Json(body): Json<CreateDictItemCmd>,
) -> Result<(StatusCode, Json<DictItemDto>), AppError> {
    auth_user.require_permission("system:dict:create")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let created =
        DictService::create_item(db, auth_user.id, type_id, body, auth_user.request_id).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_dict_item(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(item_id): Path<Uuid>,
    Json(body): Json<UpdateDictItemCmd>,
) -> Result<Json<DictItemDto>, AppError> {
    auth_user.require_permission("system:dict:update")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        DictService::update_item(db, auth_user.id, item_id, body, auth_user.request_id).await?,
    ))
}

pub async fn delete_dict_item(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(item_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    auth_user.require_permission("system:dict:delete")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    DictService::delete_item(db, auth_user.id, item_id, auth_user.request_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// 公共字典查询接口（需登录），仅返回启用状态（`ACTIVE`）的字典项。
pub async fn get_dict_data(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(dict_code): Path<String>,
) -> Result<Json<DictDataResponse>, AppError> {
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        DictService::get_data_by_code(db, &dict_code, auth_user.request_id).await?,
    ))
}
