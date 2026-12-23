//! 审批流管理与待办处理路由（`/workflows/*`）。
//! 负责流程定义/节点版本化配置、待办与已办任务查询、审批通过/驳回以及实例轨迹查询。

use axum::Json;
use axum::extract::{Path, Query, State};
use common::AppError;
use http::StatusCode;
use serde::Deserialize;
use uuid::Uuid;
use workflow::application::{
    CreateWorkflowDefinitionCmd, UpdateWorkflowDefinitionCmd, WorkflowDefinitionDto,
    WorkflowDefinitionListResponse, WorkflowInstanceDto, WorkflowInstanceListResponse,
    WorkflowService, WorkflowTaskListResponse,
};

use crate::security::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct DefinitionListQuery {
    pub biz_type: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DoneTaskQuery {
    pub scope: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct InstanceListQuery {
    pub biz_type: String,
    pub biz_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct HandleTaskRequest {
    pub comment: Option<String>,
}

pub async fn list_definitions(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<DefinitionListQuery>,
) -> Result<Json<WorkflowDefinitionListResponse>, AppError> {
    auth_user.require_permission("workflow:definition:list")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        WorkflowService::list_definitions(
            db,
            query.biz_type.as_deref(),
            query.status.as_deref(),
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn create_definition(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(body): Json<CreateWorkflowDefinitionCmd>,
) -> Result<(StatusCode, Json<WorkflowDefinitionDto>), AppError> {
    auth_user.require_permission("workflow:definition:manage")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let created =
        WorkflowService::create_definition(db, auth_user.id, body, auth_user.request_id).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_definition(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateWorkflowDefinitionCmd>,
) -> Result<Json<WorkflowDefinitionDto>, AppError> {
    auth_user.require_permission("workflow:definition:manage")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        WorkflowService::update_definition(db, auth_user.id, id, body, auth_user.request_id)
            .await?,
    ))
}

pub async fn list_pending_tasks(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> Result<Json<WorkflowTaskListResponse>, AppError> {
    auth_user.require_permission("workflow:task:list")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        WorkflowService::list_pending_tasks(
            db,
            auth_user.id,
            &auth_user.role_codes,
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn list_done_tasks(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<DoneTaskQuery>,
) -> Result<Json<WorkflowTaskListResponse>, AppError> {
    auth_user.require_permission("workflow:task:list")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        WorkflowService::list_done_tasks(
            db,
            auth_user.id,
            &auth_user.role_codes,
            query.scope.as_deref(),
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn approve_task(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<HandleTaskRequest>,
) -> Result<Json<WorkflowInstanceDto>, AppError> {
    auth_user.ensure_can_mutate_business_data()?;
    auth_user.require_permission("workflow:task:handle")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        WorkflowService::handle_task(
            db,
            auth_user.id,
            &auth_user.role_codes,
            id,
            true,
            body.comment.as_deref(),
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn reject_task(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<HandleTaskRequest>,
) -> Result<Json<WorkflowInstanceDto>, AppError> {
    auth_user.ensure_can_mutate_business_data()?;
    auth_user.require_permission("workflow:task:handle")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        WorkflowService::handle_task(
            db,
            auth_user.id,
            &auth_user.role_codes,
            id,
            false,
            body.comment.as_deref(),
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn list_instances(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<InstanceListQuery>,
) -> Result<Json<WorkflowInstanceListResponse>, AppError> {
    auth_user.require_any_permission(&["workflow:task:list", "business:daily:list"])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        WorkflowService::list_instances_by_biz(
            db,
            &query.biz_type,
            query.biz_id,
            auth_user.id,
            &auth_user.role_codes,
            auth_user.request_id,
        )
        .await?,
    ))
}
