//! 营业日报核心业务路由。
//! 包含 `/stores`、`/business/dailies` CRUD、提交/撤回/审核/驳回、月结锁定/解锁以及 `/business/corrections` 更正审批。

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Response};
use business::application::{
    AdjustmentItemDto, AdjustmentListResponse, BusinessService, CorrectionResponse, CreateDailyCmd,
    DailyListResponse, DailyRecordDto, ReviewRecordDto, StoreListResponse, UpdateDailyCmd,
};
use business::calc::DailyRawInput;
use chrono::{Duration, Utc};
use common::AppError;
use http::header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE};
use http::{HeaderMap, HeaderValue, StatusCode};
use serde::Deserialize;
use uuid::Uuid;
use workflow::domain::ReviewAction;

use crate::routes::daily_export::{build_dailies_workbook, build_export_filename};
use crate::security::AuthUser;
use crate::state::AppState;

const EXPORT_PAGE_SIZE: u64 = 100;
const EXPORT_MAX_ROWS: usize = 5000;

fn scoped_owner_for_daily_list(auth_user: &AuthUser) -> Option<Uuid> {
    let can_view_store = auth_user.has_permission("business:daily:approve")
        || auth_user.has_permission("business:report:monthly")
        || auth_user.role_codes.iter().any(|r| {
            r == "SUPER_ADMIN" || r == "STORE_ADMIN" || r == "STORE_MANAGER" || r == "FINANCE"
        });
    if can_view_store {
        None
    } else {
        Some(auth_user.id)
    }
}

fn encode_rfc5987(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 3);
    for byte in input.bytes() {
        let is_unreserved = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if is_unreserved {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push_str(&format!("{byte:02X}"));
        }
    }
    out
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyListQuery {
    pub month: Option<String>,
    pub status: Option<String>,
    pub store_id: Option<Uuid>,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct AdjustmentListQuery {
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowActionRequest {
    pub version: i32,
    pub comment: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCorrectionRequest {
    pub reason: String,
    pub input: DailyRawInput,
}

#[derive(Debug, Deserialize)]
pub struct RejectAdjustmentRequest {
    pub reason: String,
}

pub async fn list_stores(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> Result<Json<StoreListResponse>, AppError> {
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        BusinessService::list_stores(db, auth_user.request_id).await?,
    ))
}

pub async fn list_dailies(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<DailyListQuery>,
) -> Result<Json<DailyListResponse>, AppError> {
    auth_user.require_any_permission(&[
        "business:daily:list",
        "business:daily:approve",
        "business:report:daily",
        "business:report:monthly",
    ])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let scoped_owner = scoped_owner_for_daily_list(&auth_user);
    Ok(Json(
        BusinessService::list_dailies_scoped(
            db,
            query.month.as_deref(),
            query.status.as_deref(),
            query.store_id,
            query.page.unwrap_or(1),
            query.page_size.unwrap_or(31),
            auth_user.request_id,
            scoped_owner,
        )
        .await?,
    ))
}

pub async fn export_dailies(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<DailyListQuery>,
) -> Result<Response, AppError> {
    auth_user.require_any_permission(&[
        "business:daily:list",
        "business:daily:approve",
        "business:report:daily",
        "business:report:monthly",
    ])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let scoped_owner = scoped_owner_for_daily_list(&auth_user);

    let mut all_rows: Vec<DailyRecordDto> = Vec::new();
    let mut page: u64 = 1;
    loop {
        let resp = BusinessService::list_dailies_scoped(
            db,
            query.month.as_deref(),
            query.status.as_deref(),
            query.store_id,
            page,
            EXPORT_PAGE_SIZE,
            auth_user.request_id.clone(),
            scoped_owner,
        )
        .await?;
        let fetched_len = resp.items.len();
        all_rows.extend(resp.items);
        if all_rows.len() >= EXPORT_MAX_ROWS
            || fetched_len == 0
            || (all_rows.len() as i64) >= resp.total
        {
            break;
        }
        page += 1;
    }

    if all_rows.len() > EXPORT_MAX_ROWS {
        all_rows.truncate(EXPORT_MAX_ROWS);
    }
    all_rows.sort_by(|a, b| a.business_date.cmp(&b.business_date));

    let bytes = build_dailies_workbook(&all_rows, query.month.as_deref(), query.status.as_deref())
        .map_err(|_| AppError::Internal {
            request_id: auth_user.request_id.clone(),
        })?;

    let (ascii_name, cn_name) =
        build_export_filename(query.month.as_deref(), query.status.as_deref());
    let disposition = format!(
        "attachment; filename=\"{ascii_name}\"; filename*=UTF-8''{}",
        encode_rfc5987(&cn_name)
    );

    let mut response = (StatusCode::OK, bytes).into_response();
    let headers = response.headers_mut();
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static(
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),
    );
    if let Ok(val) = HeaderValue::from_str(&disposition) {
        headers.insert(CONTENT_DISPOSITION, val);
    }
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

pub async fn get_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<DailyRecordDto>, AppError> {
    auth_user.require_any_permission(&[
        "business:daily:list",
        "business:daily:approve",
        "business:report:daily",
        "business:report:monthly",
    ])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let dto = BusinessService::get_daily(db, id, auth_user.request_id.clone()).await?;
    let can_view_store = auth_user.has_permission("business:daily:approve")
        || auth_user.has_permission("business:report:monthly")
        || auth_user
            .role_codes
            .iter()
            .any(|r| r == "SUPER_ADMIN" || r == "STORE_ADMIN" || r == "STORE_MANAGER");
    if !can_view_store && dto.created_by != Some(auth_user.id) {
        return Err(AppError::Forbidden {
            request_id: auth_user.request_id,
        });
    }
    Ok(Json(dto))
}

pub async fn create_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    headers: HeaderMap,
    Json(body): Json<CreateDailyCmd>,
) -> Result<Json<DailyRecordDto>, AppError> {
    auth_user.ensure_can_mutate_business_data()?;
    auth_user.require_permission("business:daily:create")?;
    let from_miniapp = body.source_type.as_deref() == Some("MINI_PROGRAM")
        || headers
            .get("x-client-type")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.trim().eq_ignore_ascii_case("MINIAPP"))
            .unwrap_or(false);
    if from_miniapp {
        let today = (Utc::now() + Duration::hours(8))
            .date_naive()
            .format("%Y-%m-%d")
            .to_string();
        if body.business_date.trim() != today {
            return Err(AppError::BadRequest {
                code: "MINIAPP_TODAY_ONLY".to_owned(),
                message: "小程序仅允许填报当日数据，历史日期补填请在管理平台操作".to_owned(),
                request_id: auth_user.request_id,
            });
        }
    }
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        BusinessService::create_daily(db, auth_user.id, body, auth_user.request_id).await?,
    ))
}

pub async fn update_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateDailyCmd>,
) -> Result<Json<DailyRecordDto>, AppError> {
    auth_user.ensure_can_mutate_business_data()?;
    auth_user.require_permission("business:daily:update")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let existing = BusinessService::get_daily(db, id, auth_user.request_id.clone()).await?;
    if existing.created_by != Some(auth_user.id) {
        return Err(AppError::Forbidden {
            request_id: auth_user.request_id,
        });
    }
    Ok(Json(
        BusinessService::update_daily(db, auth_user.id, id, body, auth_user.request_id).await?,
    ))
}

pub async fn submit_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<WorkflowActionRequest>,
) -> Result<Json<DailyRecordDto>, AppError> {
    auth_user.ensure_can_mutate_business_data()?;
    auth_user.require_permission("business:daily:submit")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let existing = BusinessService::get_daily(db, id, auth_user.request_id.clone()).await?;
    if existing.created_by != Some(auth_user.id) {
        return Err(AppError::Forbidden {
            request_id: auth_user.request_id,
        });
    }
    Ok(Json(
        BusinessService::apply_workflow_action(
            db,
            auth_user.id,
            &auth_user.role_codes,
            id,
            body.version,
            ReviewAction::Submit,
            body.comment.as_deref(),
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn withdraw_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<WorkflowActionRequest>,
) -> Result<Json<DailyRecordDto>, AppError> {
    auth_user.ensure_can_mutate_business_data()?;
    auth_user.require_permission("business:daily:withdraw")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let existing = BusinessService::get_daily(db, id, auth_user.request_id.clone()).await?;
    if existing.created_by != Some(auth_user.id) {
        return Err(AppError::Forbidden {
            request_id: auth_user.request_id,
        });
    }
    Ok(Json(
        BusinessService::apply_workflow_action(
            db,
            auth_user.id,
            &auth_user.role_codes,
            id,
            body.version,
            ReviewAction::Withdraw,
            body.comment.as_deref(),
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn approve_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<WorkflowActionRequest>,
) -> Result<Json<DailyRecordDto>, AppError> {
    auth_user.ensure_can_mutate_business_data()?;
    auth_user.require_permission("business:daily:approve")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        BusinessService::apply_workflow_action(
            db,
            auth_user.id,
            &auth_user.role_codes,
            id,
            body.version,
            ReviewAction::Approve,
            body.comment.as_deref(),
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn reject_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<WorkflowActionRequest>,
) -> Result<Json<DailyRecordDto>, AppError> {
    auth_user.ensure_can_mutate_business_data()?;
    auth_user.require_permission("business:daily:reject")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        BusinessService::apply_workflow_action(
            db,
            auth_user.id,
            &auth_user.role_codes,
            id,
            body.version,
            ReviewAction::Reject,
            body.comment.as_deref(),
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn lock_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<WorkflowActionRequest>,
) -> Result<Json<DailyRecordDto>, AppError> {
    auth_user.ensure_can_mutate_business_data()?;
    auth_user.require_any_permission(&["business:daily:approve", "business:daily:correct"])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        BusinessService::apply_workflow_action(
            db,
            auth_user.id,
            &auth_user.role_codes,
            id,
            body.version,
            ReviewAction::Lock,
            body.comment.as_deref(),
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn unlock_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<WorkflowActionRequest>,
) -> Result<Json<DailyRecordDto>, AppError> {
    auth_user.ensure_can_mutate_business_data()?;
    auth_user.require_permission("business:daily:correct")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        BusinessService::apply_workflow_action(
            db,
            auth_user.id,
            &auth_user.role_codes,
            id,
            body.version,
            ReviewAction::Unlock,
            body.comment.as_deref(),
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn request_correction(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<CreateCorrectionRequest>,
) -> Result<Json<CorrectionResponse>, AppError> {
    auth_user.ensure_can_mutate_business_data()?;
    auth_user.require_permission("business:daily:correct")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        BusinessService::request_correction(
            db,
            auth_user.id,
            id,
            &body.reason,
            &body.input,
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn list_corrections(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<AdjustmentListQuery>,
) -> Result<Json<AdjustmentListResponse>, AppError> {
    auth_user.require_any_permission(&[
        "business:daily:list",
        "business:daily:approve",
        "business:daily:correct",
    ])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        BusinessService::list_adjustments(db, query.status.as_deref(), auth_user.request_id)
            .await?,
    ))
}

pub async fn approve_correction(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<AdjustmentItemDto>, AppError> {
    auth_user.ensure_can_mutate_business_data()?;
    auth_user.require_permission("business:daily:correct")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        BusinessService::approve_adjustment(db, auth_user.id, id, auth_user.request_id).await?,
    ))
}

pub async fn reject_correction(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<RejectAdjustmentRequest>,
) -> Result<Json<AdjustmentItemDto>, AppError> {
    auth_user.ensure_can_mutate_business_data()?;
    auth_user.require_permission("business:daily:correct")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        BusinessService::reject_adjustment(
            db,
            auth_user.id,
            id,
            &body.reason,
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn get_daily_reviews(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<ReviewRecordDto>>, AppError> {
    let db = state.require_db(auth_user.request_id.clone())?;
    let dto = BusinessService::get_daily(db, id, auth_user.request_id).await?;
    Ok(Json(dto.reviews))
}
