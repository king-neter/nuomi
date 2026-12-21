//! Excel 导入导出路由（`/imports*`、`/exports/{template,daily,monthly}`）。
//! 上传文件经类型/签名/大小/SHA-256 校验进入暂存表，人工裁决冲突后原子入库；导出均启用公式注入防护。

use axum::Json;
use axum::extract::{Multipart, Path, Query, State};
use http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use http::{HeaderValue, StatusCode};
use nbs_common::AppError;
use nbs_excel::application::{
    ConfirmBatchCmd, ConfirmBatchResponse, ExcelService, ImportBatchDetailResponse, ImportBatchDto,
    ImportBatchListResponse, UploadExcelCmd,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::security::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportListQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct ExportMonthQuery {
    pub month: Option<String>,
}

fn xlsx_download_response(
    file_name: &str,
    bytes: Vec<u8>,
) -> Result<(http::HeaderMap, Vec<u8>), AppError> {
    let mut headers = http::HeaderMap::new();
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static(
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),
    );
    let disp = format!("attachment; filename=\"{file_name}\"");
    if let Ok(val) = HeaderValue::from_str(&disp) {
        headers.insert(CONTENT_DISPOSITION, val);
    }
    Ok((headers, bytes))
}

pub async fn upload_import(
    State(state): State<AppState>,
    auth_user: AuthUser,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<ImportBatchDetailResponse>), AppError> {
    auth_user.require_permission("business:excel:upload")?;
    let rid = auth_user.request_id.clone();
    let db = state.require_db(rid.clone())?;

    let mut file_name = String::new();
    let mut file_bytes: Vec<u8> = Vec::new();
    let mut store_id: Option<Uuid> = None;
    let mut import_type = "DAILY_REPORT".to_owned();
    let mut import_mode = "INSERT_ONLY".to_owned();
    let mut source_system = "LEHUO_EXCEL".to_owned();

    let max_bytes = state
        .config
        .max_upload_size_mb
        .max(1)
        .saturating_mul(1024 * 1024);

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| AppError::BadRequest {
            code: "INVALID_MULTIPART".to_owned(),
            message: "无法读取上传表单数据".to_owned(),
            request_id: rid.clone(),
        })?
    {
        let name = field.name().unwrap_or("").to_owned();
        match name.as_str() {
            "file" => {
                if let Some(fname) = field.file_name() {
                    file_name = fname.to_owned();
                }
                let data = field.bytes().await.map_err(|_| AppError::BadRequest {
                    code: "READ_UPLOAD_FAILED".to_owned(),
                    message: "读取上传文件失败".to_owned(),
                    request_id: rid.clone(),
                })?;
                if (data.len() as u64) > max_bytes {
                    return Err(AppError::BadRequest {
                        code: "FILE_TOO_LARGE".to_owned(),
                        message: format!(
                            "文件大小超过限制（最大 {} MB）",
                            state.config.max_upload_size_mb
                        ),
                        request_id: rid,
                    });
                }
                file_bytes = data.to_vec();
            }
            "storeId" => {
                if let Ok(txt) = field.text().await {
                    store_id = Uuid::parse_str(txt.trim()).ok();
                }
            }
            "importType" => {
                if let Ok(txt) = field.text().await
                    && !txt.trim().is_empty()
                {
                    import_type = txt.trim().to_owned();
                }
            }
            "importMode" => {
                if let Ok(txt) = field.text().await
                    && !txt.trim().is_empty()
                {
                    import_mode = txt.trim().to_owned();
                }
            }
            "sourceSystem" => {
                if let Ok(txt) = field.text().await
                    && !txt.trim().is_empty()
                {
                    source_system = txt.trim().to_owned();
                }
            }
            _ => {}
        }
    }

    let store_id = store_id.ok_or_else(|| AppError::BadRequest {
        code: "STORE_REQUIRED".to_owned(),
        message: "必须指定目标门店 ID（storeId）".to_owned(),
        request_id: rid.clone(),
    })?;

    let detail = ExcelService::upload_and_parse(
        db,
        auth_user.id,
        UploadExcelCmd {
            store_id,
            upload_dir: &state.config.upload_dir,
            max_size_mb: state.config.max_upload_size_mb,
            file_name: &file_name,
            bytes: &file_bytes,
            import_type: &import_type,
            import_mode: &import_mode,
            source_system: &source_system,
        },
        rid,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(detail)))
}

pub async fn list_imports(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<ImportListQuery>,
) -> Result<Json<ImportBatchListResponse>, AppError> {
    auth_user.require_any_permission(&[
        "business:excel:upload",
        "business:excel:validate",
        "business:excel:confirm",
    ])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        ExcelService::list_batches(
            db,
            query.page.unwrap_or(1),
            query.page_size.unwrap_or(20),
            auth_user.request_id,
        )
        .await?,
    ))
}

pub async fn get_import(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ImportBatchDetailResponse>, AppError> {
    auth_user.require_any_permission(&[
        "business:excel:upload",
        "business:excel:validate",
        "business:excel:confirm",
    ])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        ExcelService::get_batch_detail(db, id, auth_user.request_id).await?,
    ))
}

pub async fn validate_import(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ImportBatchDetailResponse>, AppError> {
    auth_user.require_permission("business:excel:validate")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        ExcelService::validate_batch(db, auth_user.id, id, auth_user.request_id).await?,
    ))
}

pub async fn preview_import(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ImportBatchDetailResponse>, AppError> {
    auth_user.require_any_permission(&[
        "business:excel:upload",
        "business:excel:validate",
        "business:excel:confirm",
    ])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        ExcelService::get_batch_detail(db, id, auth_user.request_id).await?,
    ))
}

pub async fn confirm_import(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<ConfirmBatchCmd>,
) -> Result<Json<ConfirmBatchResponse>, AppError> {
    auth_user.require_permission("business:excel:confirm")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        ExcelService::confirm_batch(db, auth_user.id, id, body, auth_user.request_id).await?,
    ))
}

pub async fn cancel_import(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ImportBatchDto>, AppError> {
    auth_user.require_any_permission(&["business:excel:upload", "business:excel:confirm"])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        ExcelService::cancel_batch(db, auth_user.id, id, auth_user.request_id).await?,
    ))
}

pub async fn export_template(_auth_user: AuthUser) -> Result<(http::HeaderMap, Vec<u8>), AppError> {
    let bytes = ExcelService::export_template_xlsx()?;
    xlsx_download_response("NBS_daily_import_template.xlsx", bytes)
}

pub async fn export_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<ExportMonthQuery>,
) -> Result<(http::HeaderMap, Vec<u8>), AppError> {
    auth_user.require_permission("business:excel:export")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let month = query.month.unwrap_or_else(|| "2026-02".to_owned());
    let (file_name, bytes) =
        ExcelService::export_daily_xlsx(db, &month, auth_user.request_id).await?;
    xlsx_download_response(&file_name, bytes)
}

pub async fn export_monthly(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<ExportMonthQuery>,
) -> Result<(http::HeaderMap, Vec<u8>), AppError> {
    auth_user.require_permission("business:excel:export")?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let month = query.month.unwrap_or_else(|| "2026-02".to_owned());
    let (file_name, bytes) =
        ExcelService::export_monthly_xlsx(db, &month, auth_user.request_id).await?;
    xlsx_download_response(&file_name, bytes)
}
