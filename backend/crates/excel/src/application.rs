//! nbs-excel Application Service 层：Excel 上传解析、校验预览、冲突处理、事务确认入库与真实 .xlsx 导出。
//! 严禁使用 f32/f64 参与金额运算，严禁跳过审核直接把导入数据置为 APPROVED。

use calamine::{Data, Reader, Xlsx, open_workbook_from_rs};
use chrono::{DateTime, NaiveDate, Utc};
use nbs_app_core::entities::{business_daily, import_batches, import_rows};
use nbs_audit::application::AuditService;
use nbs_audit::infrastructure::NewAuditLog;
use nbs_business::application::{BusinessService, DailyRecordDto, ReportService};
use nbs_business::calc::DailyRawInput;
use nbs_business::infrastructure::{DailyRepository, StoreRepository};
use nbs_common::AppError;
use rust_decimal::Decimal;
use rust_xlsxwriter::{Color, Format, Workbook};
use sea_orm::{ActiveModelTrait, DatabaseConnection, Set, TransactionTrait};
use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};
use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use uuid::Uuid;

use crate::domain::{
    CellError, ConflictAction, FieldConflict, ImportMode, STANDARD_COLUMNS, batch_status,
    build_controlled_storage_path, detect_conflicts, map_headers, parse_import_mode,
    parse_import_row, row_status, sanitize_excel_text, validate_upload_file,
    validate_xlsx_signature,
};
use crate::infrastructure::ExcelRepository;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportBatchDto {
    pub id: Uuid,
    pub file_name: String,
    pub file_hash: String,
    pub import_type: String,
    pub import_mode: String,
    pub source_system: String,
    pub store_id: Uuid,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub imported_by: Option<Uuid>,
    pub total_rows: i32,
    pub valid_rows: i32,
    pub error_rows: i32,
    pub conflict_rows: i32,
    pub status: String,
    pub duplicate_hash_warning: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub confirmed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportBatchListResponse {
    pub items: Vec<ImportBatchDto>,
    pub total: i64,
    pub page: u64,
    pub page_size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRowDto {
    pub id: Uuid,
    pub batch_id: Uuid,
    pub sheet_name: String,
    pub row_number: i32,
    pub business_date: Option<String>,
    pub raw_data: JsonValue,
    pub normalized_data: Option<JsonValue>,
    pub validation_errors: JsonValue,
    pub conflict_data: Option<JsonValue>,
    pub target_daily_id: Option<Uuid>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportBatchDetailResponse {
    pub batch: ImportBatchDto,
    pub duplicate_batch_ids: Vec<Uuid>,
    pub rows: Vec<ImportRowDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowResolutionCmd {
    pub row_id: Uuid,
    pub action: String,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmBatchCmd {
    pub mode: Option<String>,
    #[serde(default)]
    pub resolutions: Vec<RowResolutionCmd>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmBatchResponse {
    pub batch: ImportBatchDto,
    pub inserted_count: usize,
    pub updated_count: usize,
    pub skipped_count: usize,
    pub reconciled_count: usize,
}

pub struct UploadExcelCmd<'a> {
    pub store_id: Uuid,
    pub upload_dir: &'a str,
    pub max_size_mb: u64,
    pub file_name: &'a str,
    pub bytes: &'a [u8],
    pub import_type: &'a str,
    pub import_mode: &'a str,
    pub source_system: &'a str,
}

fn to_batch_dto(m: import_batches::Model, duplicate_hash_warning: bool) -> ImportBatchDto {
    ImportBatchDto {
        id: m.id,
        file_name: m.file_name,
        file_hash: m.file_hash,
        import_type: m.import_type,
        import_mode: m.import_mode,
        source_system: m.source_system,
        store_id: m.store_id,
        date_from: m.date_from.map(|d| d.format("%Y-%m-%d").to_string()),
        date_to: m.date_to.map(|d| d.format("%Y-%m-%d").to_string()),
        imported_by: m.imported_by,
        total_rows: m.total_rows,
        valid_rows: m.valid_rows,
        error_rows: m.error_rows,
        conflict_rows: m.conflict_rows,
        status: m.status,
        duplicate_hash_warning,
        created_at: m.created_at,
        updated_at: m.updated_at,
        confirmed_at: m.confirmed_at,
    }
}

fn to_row_dto(m: import_rows::Model) -> ImportRowDto {
    let business_date = m
        .normalized_data
        .as_ref()
        .and_then(|v| v.get("businessDate"))
        .and_then(|v| v.as_str())
        .map(ToOwned::to_owned);
    ImportRowDto {
        id: m.id,
        batch_id: m.batch_id,
        sheet_name: m.sheet_name,
        row_number: m.row_number,
        business_date,
        raw_data: m.raw_data,
        normalized_data: m.normalized_data,
        validation_errors: m.validation_errors,
        conflict_data: m.conflict_data,
        target_daily_id: m.target_daily_id,
        status: m.status,
    }
}

/// 将 calamine 单元格安全转为字符串，不直接参与浮点金额计算。
fn cell_to_string(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_owned(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => format!("{f}"),
        Data::Bool(b) => b.to_string(),
        Data::DateTime(dt) => {
            if let Some(naive) = dt.is_datetime().then_some(dt.as_f64()) {
                crate::domain::excel_serial_to_date(naive.floor() as i64)
                    .map(|d| d.format("%Y-%m-%d").to_string())
                    .unwrap_or_else(|| dt.to_string())
            } else {
                dt.to_string()
            }
        }
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.trim().to_owned(),
        Data::Error(e) => format!("#ERR({e:?})"),
    }
}

fn compute_batch_status(error_rows: i32, conflict_rows: i32) -> &'static str {
    if error_rows > 0 {
        batch_status::HAS_ERRORS
    } else if conflict_rows > 0 {
        batch_status::HAS_CONFLICTS
    } else {
        batch_status::READY_TO_CONFIRM
    }
}

fn build_daily_input_from_metrics(
    m: Option<nbs_app_core::entities::daily_metrics::Model>,
) -> DailyRawInput {
    match m {
        Some(m) => DailyRawInput {
            net_fee_third_party: m.net_fee_third_party,
            net_fee_cash: m.net_fee_cash,
            meituan_amount: m.meituan_amount,
            douyin_amount: m.douyin_amount,
            noodle_sausage_tissue: m.noodle_sausage_tissue,
            snacks: m.snacks,
            fridge_drinks: m.fridge_drinks,
            homemade_goods: m.homemade_goods,
            errand_cigarette_betelnut: m.errand_cigarette_betelnut,
            rice_noodles: m.rice_noodles,
            tea_water: m.tea_water,
            prize_parking_voucher: m.prize_parking_voucher,
            voucher_gift_amount: m.voucher_gift_amount,
            third_party_total: m.third_party_total,
            boss_reward: m.boss_reward,
            recharge_gift: m.recharge_gift,
            net_fee_consumption: m.consumption_amount,
            online_count: m.online_count,
            online_duration: m.online_duration,
            drink_cups: m.drink_cups,
            new_members: m.new_members,
            electricity_usage: m.electricity_usage,
        },
        None => DailyRawInput {
            net_fee_third_party: Decimal::ZERO,
            net_fee_cash: Decimal::ZERO,
            meituan_amount: Decimal::ZERO,
            douyin_amount: Decimal::ZERO,
            noodle_sausage_tissue: Decimal::ZERO,
            snacks: Decimal::ZERO,
            fridge_drinks: Decimal::ZERO,
            homemade_goods: Decimal::ZERO,
            errand_cigarette_betelnut: Decimal::ZERO,
            rice_noodles: Decimal::ZERO,
            tea_water: Decimal::ZERO,
            prize_parking_voucher: Decimal::ZERO,
            voucher_gift_amount: Decimal::ZERO,
            third_party_total: Decimal::ZERO,
            boss_reward: Decimal::ZERO,
            recharge_gift: Decimal::ZERO,
            net_fee_consumption: Decimal::ZERO,
            online_count: 0,
            online_duration: Decimal::ZERO,
            drink_cups: 0,
            new_members: 0,
            electricity_usage: None,
        },
    }
}

struct ParsedRowStage {
    sheet_name: String,
    row_number: i32,
    raw_data: JsonValue,
    normalized_data: Option<JsonValue>,
    validation_errors: JsonValue,
    conflict_data: Option<JsonValue>,
    target_daily_id: Option<Uuid>,
    status: String,
    business_date: Option<NaiveDate>,
}

type ParsedSheetRows = (String, Vec<(i32, HashMap<String, String>)>);

fn parse_workbook_bytes(bytes: &[u8], rid: Option<String>) -> Result<ParsedSheetRows, AppError> {
    let cursor = Cursor::new(bytes.to_vec());
    let mut workbook: Xlsx<_> =
        open_workbook_from_rs(cursor).map_err(|_| AppError::BadRequest {
            code: "INVALID_XLSX".to_owned(),
            message: "无法解析 .xlsx 文件，请确认文件未损坏且为标准工作簿格式".to_owned(),
            request_id: rid.clone(),
        })?;

    let sheet_names = workbook.sheet_names();
    let sheet_name = sheet_names
        .first()
        .cloned()
        .ok_or_else(|| AppError::BadRequest {
            code: "EMPTY_WORKBOOK".to_owned(),
            message: "工作簿不包含任何工作表".to_owned(),
            request_id: rid.clone(),
        })?;

    let range = workbook
        .worksheet_range(&sheet_name)
        .map_err(|_| AppError::BadRequest {
            code: "READ_SHEET_FAILED".to_owned(),
            message: format!("无法读取工作表 '{sheet_name}'"),
            request_id: rid.clone(),
        })?;

    let mut rows_iter = range.rows().enumerate();
    let Some((_, header_cells)) = rows_iter.next() else {
        return Err(AppError::BadRequest {
            code: "EMPTY_SHEET".to_owned(),
            message: "工作表为空，缺少表头行".to_owned(),
            request_id: rid,
        });
    };

    let raw_headers: Vec<String> = header_cells.iter().map(cell_to_string).collect();
    let header_map = map_headers(&sheet_name, 1, &raw_headers).map_err(|errs| {
        let msg = errs
            .iter()
            .map(|e| e.message.as_str())
            .collect::<Vec<_>>()
            .join("；");
        AppError::BadRequest {
            code: "MISSING_HEADERS".to_owned(),
            message: msg,
            request_id: rid.clone(),
        }
    })?;

    let mut data_rows = Vec::new();
    for (idx, cells) in rows_iter {
        let row_num = (idx + 1) as i32;
        let all_empty = cells.iter().all(|c| cell_to_string(c).trim().is_empty());
        if all_empty {
            continue;
        }
        let mut by_header = HashMap::new();
        for (col_idx, col_def) in &header_map {
            let val = cells.get(*col_idx).map(cell_to_string).unwrap_or_default();
            by_header.insert(col_def.header.to_owned(), val);
        }
        data_rows.push((row_num, by_header));
    }

    if data_rows.is_empty() {
        return Err(AppError::BadRequest {
            code: "NO_DATA_ROWS".to_owned(),
            message: "工作表中未找到有效数据行".to_owned(),
            request_id: rid,
        });
    }

    Ok((sheet_name, data_rows))
}

async fn evaluate_row_against_db(
    db: &DatabaseConnection,
    store_id: Uuid,
    sheet_name: &str,
    row_number: i32,
    raw_by_header: &HashMap<String, String>,
    seen_dates: &mut HashSet<String>,
) -> ParsedRowStage {
    let raw_data = serde_json::to_value(raw_by_header).unwrap_or_else(|_| json!({}));
    let (normalized_opt, mut errors) = parse_import_row(sheet_name, row_number, raw_by_header);

    let Some(norm) = normalized_opt else {
        return ParsedRowStage {
            sheet_name: sheet_name.to_owned(),
            row_number,
            raw_data,
            normalized_data: None,
            validation_errors: serde_json::to_value(&errors).unwrap_or_else(|_| json!([])),
            conflict_data: None,
            target_daily_id: None,
            status: row_status::ERROR.to_owned(),
            business_date: None,
        };
    };

    if !seen_dates.insert(norm.business_date.clone()) {
        errors.push(CellError {
            sheet: sheet_name.to_owned(),
            row: row_number,
            column: "营业日期".to_owned(),
            message: format!("文件内存在重复营业日期 {}", norm.business_date),
        });
        return ParsedRowStage {
            sheet_name: sheet_name.to_owned(),
            row_number,
            raw_data,
            normalized_data: Some(serde_json::to_value(&norm).unwrap_or_else(|_| json!({}))),
            validation_errors: serde_json::to_value(&errors).unwrap_or_else(|_| json!([])),
            conflict_data: None,
            target_daily_id: None,
            status: row_status::ERROR.to_owned(),
            business_date: None,
        };
    }

    let parsed_date = NaiveDate::parse_from_str(&norm.business_date, "%Y-%m-%d").ok();
    let mut conflict_data: Option<JsonValue> = None;
    let mut target_daily_id: Option<Uuid> = None;
    let mut status = row_status::VALID.to_owned();

    if let Some(date) = parsed_date
        && let Ok(Some(existing)) =
            ExcelRepository::find_daily_by_store_date(db, store_id, date).await
    {
        target_daily_id = Some(existing.id);
        let existing_metrics = DailyRepository::find_metrics(db, existing.id)
            .await
            .ok()
            .flatten();
        let existing_input = build_daily_input_from_metrics(existing_metrics);
        let field_diffs: Vec<FieldConflict> = detect_conflicts(&existing_input, &norm.input);
        let is_locked_or_approved = existing.status == "APPROVED" || existing.status == "LOCKED";

        if !field_diffs.is_empty() || is_locked_or_approved {
            status = row_status::CONFLICT.to_owned();
            conflict_data = Some(json!({
                "existingDailyId": existing.id,
                "existingStatus": existing.status,
                "existingVersion": existing.version,
                "immutable": is_locked_or_approved,
                "fields": field_diffs,
            }));
        }
    }

    ParsedRowStage {
        sheet_name: sheet_name.to_owned(),
        row_number,
        raw_data,
        normalized_data: Some(serde_json::to_value(&norm).unwrap_or_else(|_| json!({}))),
        validation_errors: json!([]),
        conflict_data,
        target_daily_id,
        status,
        business_date: parsed_date,
    }
}

pub struct ExcelService;

impl ExcelService {
    pub async fn upload_and_parse(
        db: &DatabaseConnection,
        actor_id: Uuid,
        cmd: UploadExcelCmd<'_>,
        rid: Option<String>,
    ) -> Result<ImportBatchDetailResponse, AppError> {
        let validation =
            validate_upload_file(cmd.file_name, cmd.bytes, cmd.max_size_mb, rid.clone())?;
        validate_xlsx_signature(cmd.bytes, rid.clone())?;
        let mode = parse_import_mode(cmd.import_mode, rid.clone())?;

        // 确认门店存在
        StoreRepository::find_by_id(db, cmd.store_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "目标门店不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let (sheet_name, raw_rows) = parse_workbook_bytes(cmd.bytes, rid.clone())?;

        // 检查重复文件哈希（仅提示，不替代业务幂等）
        let duplicates = ExcelRepository::find_duplicate_by_hash(db, &validation.file_hash, None)
            .await
            .unwrap_or_default();
        let dup_ids: Vec<Uuid> = duplicates.iter().map(|d| d.id).collect();
        let has_dup = !dup_ids.is_empty();

        // 写入受控目录
        let batch_id = Uuid::new_v4();
        let storage_path = build_controlled_storage_path(cmd.upload_dir, batch_id);
        if let Some(parent) = storage_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?;
        }
        tokio::fs::write(&storage_path, cmd.bytes)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let mut seen_dates = HashSet::new();
        let mut staged = Vec::with_capacity(raw_rows.len());
        let mut valid_count: i32 = 0;
        let mut error_count: i32 = 0;
        let mut conflict_count: i32 = 0;
        let mut date_from: Option<NaiveDate> = None;
        let mut date_to: Option<NaiveDate> = None;

        for (row_num, by_header) in raw_rows {
            let item = evaluate_row_against_db(
                db,
                cmd.store_id,
                &sheet_name,
                row_num,
                &by_header,
                &mut seen_dates,
            )
            .await;
            if let Some(d) = item.business_date {
                date_from = Some(date_from.map_or(d, |cur| cur.min(d)));
                date_to = Some(date_to.map_or(d, |cur| cur.max(d)));
            }
            match item.status.as_str() {
                row_status::ERROR => error_count += 1,
                row_status::CONFLICT => conflict_count += 1,
                _ => valid_count += 1,
            }
            staged.push(item);
        }

        let total_rows = staged.len() as i32;
        let status = compute_batch_status(error_count, conflict_count);
        let now = Utc::now();
        let storage_key = format!("{batch_id}.xlsx");
        let import_type = if cmd.import_type.trim().is_empty() {
            "DAILY_REPORT"
        } else {
            cmd.import_type.trim()
        };
        let source_system = if cmd.source_system.trim().is_empty() {
            "LEHUO_EXCEL"
        } else {
            cmd.source_system.trim()
        };

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let batch_model = import_batches::ActiveModel {
            id: Set(batch_id),
            file_name: Set(validation.file_name.clone()),
            file_hash: Set(validation.file_hash.clone()),
            import_type: Set(import_type.to_owned()),
            import_mode: Set(mode.as_str().to_owned()),
            source_system: Set(source_system.to_owned()),
            store_id: Set(cmd.store_id),
            date_from: Set(date_from),
            date_to: Set(date_to),
            imported_by: Set(Some(actor_id)),
            total_rows: Set(total_rows),
            valid_rows: Set(valid_count),
            error_rows: Set(error_count),
            conflict_rows: Set(conflict_count),
            status: Set(status.to_owned()),
            storage_key: Set(storage_key),
            created_at: Set(now),
            updated_at: Set(now),
            confirmed_at: Set(None),
        };
        let created_batch = ExcelRepository::insert_batch(&txn, batch_model)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let mut row_dtos = Vec::with_capacity(staged.len());
        for s in staged {
            let row_model = import_rows::ActiveModel {
                id: Set(Uuid::new_v4()),
                batch_id: Set(batch_id),
                sheet_name: Set(s.sheet_name),
                row_number: Set(s.row_number),
                raw_data: Set(s.raw_data),
                normalized_data: Set(s.normalized_data),
                validation_errors: Set(s.validation_errors),
                conflict_data: Set(s.conflict_data),
                target_daily_id: Set(s.target_daily_id),
                status: Set(s.status),
                created_at: Set(now),
            };
            let inserted = ExcelRepository::insert_row(&txn, row_model)
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?;
            row_dtos.push(to_row_dto(inserted));
        }

        let bid_str = batch_id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "EXCEL_IMPORT_UPLOAD",
                resource_type: "import_batch",
                resource_id: Some(&bid_str),
                request_id: rid.as_deref(),
                before_data: None,
                after_data: Some(json!({
                    "fileName": validation.file_name,
                    "totalRows": total_rows,
                    "validRows": valid_count,
                    "errorRows": error_count,
                    "conflictRows": conflict_count,
                    "status": status,
                    "duplicateHashWarning": has_dup,
                })),
            },
        )
        .await;

        txn.commit()
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;

        Ok(ImportBatchDetailResponse {
            batch: to_batch_dto(created_batch, has_dup),
            duplicate_batch_ids: dup_ids,
            rows: row_dtos,
        })
    }

    pub async fn list_batches(
        db: &DatabaseConnection,
        page: u64,
        page_size: u64,
        rid: Option<String>,
    ) -> Result<ImportBatchListResponse, AppError> {
        let page = page.max(1);
        let page_size = page_size.clamp(1, 100);
        let (rows, total) = ExcelRepository::list_batches_page(db, page, page_size)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let mut items = Vec::with_capacity(rows.len());
        for b in rows {
            let dups = ExcelRepository::find_duplicate_by_hash(db, &b.file_hash, Some(b.id))
                .await
                .unwrap_or_default();
            items.push(to_batch_dto(b, !dups.is_empty()));
        }
        Ok(ImportBatchListResponse {
            items,
            total,
            page,
            page_size,
        })
    }

    pub async fn get_batch_detail(
        db: &DatabaseConnection,
        id: Uuid,
        rid: Option<String>,
    ) -> Result<ImportBatchDetailResponse, AppError> {
        let batch = ExcelRepository::find_batch_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "导入批次不存在".to_owned(),
                request_id: rid.clone(),
            })?;
        let dups = ExcelRepository::find_duplicate_by_hash(db, &batch.file_hash, Some(batch.id))
            .await
            .unwrap_or_default();
        let dup_ids: Vec<Uuid> = dups.iter().map(|d| d.id).collect();
        let rows = ExcelRepository::list_rows_by_batch(db, id)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;
        Ok(ImportBatchDetailResponse {
            batch: to_batch_dto(batch, !dup_ids.is_empty()),
            duplicate_batch_ids: dup_ids,
            rows: rows.into_iter().map(to_row_dto).collect(),
        })
    }

    pub async fn validate_batch(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        rid: Option<String>,
    ) -> Result<ImportBatchDetailResponse, AppError> {
        let batch = ExcelRepository::find_batch_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "导入批次不存在".to_owned(),
                request_id: rid.clone(),
            })?;
        if batch.status == batch_status::CONFIRMED || batch.status == batch_status::CANCELLED {
            return Err(AppError::Conflict {
                code: "BATCH_IMMUTABLE".to_owned(),
                message: "已确认或已取消的批次不能重新校验".to_owned(),
                request_id: rid,
            });
        }

        let existing_rows = ExcelRepository::list_rows_by_batch(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let mut seen_dates = HashSet::new();
        let mut valid_count = 0;
        let mut error_count = 0;
        let mut conflict_count = 0;
        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        for row in existing_rows {
            let raw_map: HashMap<String, String> =
                serde_json::from_value(row.raw_data.clone()).unwrap_or_default();
            let evaluated = evaluate_row_against_db(
                db,
                batch.store_id,
                &row.sheet_name,
                row.row_number,
                &raw_map,
                &mut seen_dates,
            )
            .await;
            match evaluated.status.as_str() {
                row_status::ERROR => error_count += 1,
                row_status::CONFLICT => conflict_count += 1,
                _ => valid_count += 1,
            }
            let active = import_rows::ActiveModel {
                id: Set(row.id),
                normalized_data: Set(evaluated.normalized_data),
                validation_errors: Set(evaluated.validation_errors),
                conflict_data: Set(evaluated.conflict_data),
                target_daily_id: Set(evaluated.target_daily_id),
                status: Set(evaluated.status),
                ..Default::default()
            };
            ExcelRepository::update_row(&txn, active)
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?;
        }

        let next_status = compute_batch_status(error_count, conflict_count);
        let active_batch = import_batches::ActiveModel {
            id: Set(batch.id),
            valid_rows: Set(valid_count),
            error_rows: Set(error_count),
            conflict_rows: Set(conflict_count),
            status: Set(next_status.to_owned()),
            updated_at: Set(Utc::now()),
            ..Default::default()
        };
        ExcelRepository::update_batch(&txn, active_batch)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let bid_str = id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "EXCEL_IMPORT_VALIDATE",
                resource_type: "import_batch",
                resource_id: Some(&bid_str),
                request_id: rid.as_deref(),
                before_data: Some(json!({ "status": batch.status })),
                after_data: Some(json!({
                    "status": next_status,
                    "validRows": valid_count,
                    "errorRows": error_count,
                    "conflictRows": conflict_count,
                })),
            },
        )
        .await;

        txn.commit().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        Self::get_batch_detail(db, id, rid).await
    }

    pub async fn confirm_batch(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        cmd: ConfirmBatchCmd,
        rid: Option<String>,
    ) -> Result<ConfirmBatchResponse, AppError> {
        let batch = ExcelRepository::find_batch_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "导入批次不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        if batch.status == batch_status::CONFIRMED {
            return Err(AppError::Conflict {
                code: "BATCH_ALREADY_CONFIRMED".to_owned(),
                message: "该导入批次已确认入库，请勿重复提交".to_owned(),
                request_id: rid,
            });
        }
        if batch.status == batch_status::CANCELLED || batch.status == batch_status::FAILED {
            return Err(AppError::Conflict {
                code: "BATCH_NOT_CONFIRMABLE".to_owned(),
                message: "已取消或失败的批次无法确认入库".to_owned(),
                request_id: rid,
            });
        }

        let mode = parse_import_mode(
            cmd.mode.as_deref().unwrap_or(&batch.import_mode),
            rid.clone(),
        )?;

        let rows = ExcelRepository::list_rows_by_batch(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        if rows.iter().any(|r| r.status == row_status::ERROR) {
            return Err(AppError::Conflict {
                code: "BATCH_HAS_ERRORS".to_owned(),
                message: "批次存在校验错误行，请修正文件或取消批次后重新上传".to_owned(),
                request_id: rid,
            });
        }

        let mut res_map: HashMap<Uuid, (ConflictAction, Option<String>)> = HashMap::new();
        for item in &cmd.resolutions {
            let act = ConflictAction::parse(&item.action).map_err(|msg| AppError::BadRequest {
                code: "INVALID_CONFLICT_ACTION".to_owned(),
                message: msg,
                request_id: rid.clone(),
            })?;
            res_map.insert(item.row_id, (act, item.reason.clone()));
        }

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let mut inserted_count = 0usize;
        let mut updated_count = 0usize;
        let mut skipped_count = 0usize;
        let mut reconciled_count = 0usize;
        let now = Utc::now();

        for row in rows {
            if mode == ImportMode::ReconcileOnly {
                reconciled_count += 1;
                let active = import_rows::ActiveModel {
                    id: Set(row.id),
                    status: Set(row_status::CONFIRMED.to_owned()),
                    ..Default::default()
                };
                ExcelRepository::update_row(&txn, active)
                    .await
                    .map_err(|_| AppError::Internal {
                        request_id: rid.clone(),
                    })?;
                continue;
            }

            let Some(norm_json) = row.normalized_data.clone() else {
                skipped_count += 1;
                continue;
            };
            let norm: crate::domain::NormalizedImportRow = serde_json::from_value(norm_json)
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?;
            let bdate =
                NaiveDate::parse_from_str(&norm.business_date, "%Y-%m-%d").map_err(|_| {
                    AppError::Internal {
                        request_id: rid.clone(),
                    }
                })?;

            let existing = ExcelRepository::find_daily_by_store_date(&txn, batch.store_id, bdate)
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?;

            match existing {
                None => {
                    let daily_id = Uuid::new_v4();
                    let new_daily = business_daily::ActiveModel {
                        id: Set(daily_id),
                        store_id: Set(batch.store_id),
                        business_date: Set(bdate),
                        status: Set("DRAFT".to_owned()),
                        version: Set(1),
                        source_type: Set("EXCEL_IMPORT".to_owned()),
                        remark: Set(Some(format!(
                            "Excel 导入（批次 {}，文件 {}）",
                            batch.id, batch.file_name
                        ))),
                        created_by: Set(Some(actor_id)),
                        submitted_by: Set(None),
                        submitted_at: Set(None),
                        approved_by: Set(None),
                        approved_at: Set(None),
                        locked_at: Set(None),
                        created_at: Set(now),
                        updated_at: Set(now),
                    };
                    new_daily
                        .insert(&txn)
                        .await
                        .map_err(|_| AppError::Conflict {
                            code: "DAILY_ALREADY_EXISTS".to_owned(),
                            message: format!(
                                "营业日期 {} 已存在记录，导入事务已回滚",
                                norm.business_date
                            ),
                            request_id: rid.clone(),
                        })?;
                    DailyRepository::upsert_metrics(&txn, daily_id, &norm.input)
                        .await
                        .map_err(|_| AppError::Internal {
                            request_id: rid.clone(),
                        })?;

                    let active_row = import_rows::ActiveModel {
                        id: Set(row.id),
                        target_daily_id: Set(Some(daily_id)),
                        status: Set(row_status::CONFIRMED.to_owned()),
                        ..Default::default()
                    };
                    ExcelRepository::update_row(&txn, active_row)
                        .await
                        .map_err(|_| AppError::Internal {
                            request_id: rid.clone(),
                        })?;
                    inserted_count += 1;
                }
                Some(cur) => {
                    let resolution = res_map.get(&row.id);
                    let action = resolution.map(|r| r.0).unwrap_or(match mode {
                        ImportMode::InsertOnly => ConflictAction::KeepExisting,
                        ImportMode::UpdateNonConflict => {
                            if row.status == row_status::CONFLICT {
                                return Err(AppError::Conflict {
                                    code: "UNRESOLVED_CONFLICT".to_owned(),
                                    message: format!(
                                        "营业日期 {} 存在未解决冲突，请明确选择保留原值/采用导入值/跳过",
                                        norm.business_date
                                    ),
                                    request_id: rid.clone(),
                                });
                            }
                            ConflictAction::Skip
                        }
                        ImportMode::ReconcileOnly => ConflictAction::Skip,
                    });

                    match action {
                        ConflictAction::KeepExisting | ConflictAction::Skip => {
                            skipped_count += 1;
                            let active_row = import_rows::ActiveModel {
                                id: Set(row.id),
                                status: Set(row_status::SKIPPED.to_owned()),
                                ..Default::default()
                            };
                            ExcelRepository::update_row(&txn, active_row)
                                .await
                                .map_err(|_| AppError::Internal {
                                    request_id: rid.clone(),
                                })?;
                        }
                        ConflictAction::UseImport => {
                            if cur.status == "APPROVED" || cur.status == "LOCKED" {
                                let _ = txn.rollback().await;
                                return Err(AppError::Conflict {
                                    code: "CANNOT_OVERWRITE_APPROVED".to_owned(),
                                    message: format!(
                                        "营业日期 {} 已审核/锁定，禁止通过导入直接覆盖，请改走更正流程",
                                        norm.business_date
                                    ),
                                    request_id: rid,
                                });
                            }
                            let reason = resolution
                                .and_then(|r| r.1.as_deref())
                                .map(str::trim)
                                .unwrap_or("");
                            if reason.is_empty() {
                                let _ = txn.rollback().await;
                                return Err(AppError::BadRequest {
                                    code: "CONFLICT_REASON_REQUIRED".to_owned(),
                                    message: format!(
                                        "营业日期 {} 选择采用导入值时必须填写原因",
                                        norm.business_date
                                    ),
                                    request_id: rid,
                                });
                            }
                            let affected =
                                ExcelRepository::bump_daily_version(&txn, cur.id, cur.version)
                                    .await
                                    .map_err(|_| AppError::Internal {
                                        request_id: rid.clone(),
                                    })?;
                            if affected == 0 {
                                let _ = txn.rollback().await;
                                return Err(AppError::Conflict {
                                    code: "VERSION_CONFLICT".to_owned(),
                                    message: format!(
                                        "营业日期 {} 发生并发修改，请重新校验后确认",
                                        norm.business_date
                                    ),
                                    request_id: rid,
                                });
                            }
                            DailyRepository::upsert_metrics(&txn, cur.id, &norm.input)
                                .await
                                .map_err(|_| AppError::Internal {
                                    request_id: rid.clone(),
                                })?;
                            let active_row = import_rows::ActiveModel {
                                id: Set(row.id),
                                target_daily_id: Set(Some(cur.id)),
                                status: Set(row_status::CONFIRMED.to_owned()),
                                ..Default::default()
                            };
                            ExcelRepository::update_row(&txn, active_row)
                                .await
                                .map_err(|_| AppError::Internal {
                                    request_id: rid.clone(),
                                })?;
                            let did_str = cur.id.to_string();
                            AuditService::record(
                                &txn,
                                NewAuditLog {
                                    actor_user_id: Some(actor_id),
                                    action: "EXCEL_CONFLICT_USE_IMPORT",
                                    resource_type: "business_daily",
                                    resource_id: Some(&did_str),
                                    request_id: rid.as_deref(),
                                    before_data: row.conflict_data.clone(),
                                    after_data: Some(json!({ "reason": reason, "batchId": id })),
                                },
                            )
                            .await;
                            updated_count += 1;
                        }
                    }
                }
            }
        }

        let affected = ExcelRepository::mark_batch_confirmed_atomic(&txn, id, mode.as_str())
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        if affected == 0 {
            let _ = txn.rollback().await;
            return Err(AppError::Conflict {
                code: "BATCH_ALREADY_CONFIRMED".to_owned(),
                message: "批次已被其他操作确认或取消".to_owned(),
                request_id: rid,
            });
        }

        let bid_str = id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "EXCEL_IMPORT_CONFIRM",
                resource_type: "import_batch",
                resource_id: Some(&bid_str),
                request_id: rid.as_deref(),
                before_data: Some(json!({ "status": batch.status })),
                after_data: Some(json!({
                    "mode": mode.as_str(),
                    "inserted": inserted_count,
                    "updated": updated_count,
                    "skipped": skipped_count,
                    "reconciled": reconciled_count,
                })),
            },
        )
        .await;

        txn.commit().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let updated_batch = ExcelRepository::find_batch_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?
            .ok_or(AppError::Internal { request_id: None })?;
        let dups = ExcelRepository::find_duplicate_by_hash(db, &updated_batch.file_hash, Some(id))
            .await
            .unwrap_or_default();

        Ok(ConfirmBatchResponse {
            batch: to_batch_dto(updated_batch, !dups.is_empty()),
            inserted_count,
            updated_count,
            skipped_count,
            reconciled_count,
        })
    }

    pub async fn cancel_batch(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        rid: Option<String>,
    ) -> Result<ImportBatchDto, AppError> {
        let affected = ExcelRepository::mark_batch_cancelled_atomic(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        if affected == 0 {
            return Err(AppError::Conflict {
                code: "BATCH_CANNOT_CANCEL".to_owned(),
                message: "批次不存在或已确认/已取消".to_owned(),
                request_id: rid,
            });
        }
        let bid_str = id.to_string();
        AuditService::record(
            db,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "EXCEL_IMPORT_CANCEL",
                resource_type: "import_batch",
                resource_id: Some(&bid_str),
                request_id: rid.as_deref(),
                before_data: None,
                after_data: Some(json!({ "status": batch_status::CANCELLED })),
            },
        )
        .await;
        let batch = ExcelRepository::find_batch_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?
            .ok_or(AppError::Internal { request_id: None })?;
        Ok(to_batch_dto(batch, false))
    }

    /// 导出标准 23 列中文导入模板（防公式注入）。
    pub fn export_template_xlsx() -> Result<Vec<u8>, AppError> {
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        sheet
            .set_name("日报导入模板")
            .map_err(|_| AppError::Internal { request_id: None })?;

        let header_fmt = Format::new()
            .set_bold()
            .set_background_color(Color::RGB(0xE6F4FF))
            .set_border(rust_xlsxwriter::FormatBorder::Thin);
        let hint_fmt = Format::new().set_font_color(Color::RGB(0x64748B));

        for (col, def) in STANDARD_COLUMNS.iter().enumerate() {
            sheet
                .write_string_with_format(
                    0,
                    col as u16,
                    sanitize_excel_text(def.header),
                    &header_fmt,
                )
                .map_err(|_| AppError::Internal { request_id: None })?;
            let _ = sheet.set_column_width(col as u16, 15.0);
        }

        // 示例行（提示格式，不含虚假生产口径）
        let samples = [
            "2026-02-27",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0",
            "0.00",
            "0",
            "0",
            "",
        ];
        for (col, val) in samples.iter().enumerate() {
            let _ =
                sheet.write_string_with_format(1, col as u16, sanitize_excel_text(val), &hint_fmt);
        }

        workbook
            .save_to_buffer()
            .map_err(|_| AppError::Internal { request_id: None })
    }

    /// 导出某月全部营业日报（含状态与来源，文本走防公式注入转义）。
    pub async fn export_daily_xlsx(
        db: &DatabaseConnection,
        month: &str,
        rid: Option<String>,
    ) -> Result<(String, Vec<u8>), AppError> {
        let resp =
            BusinessService::list_dailies(db, Some(month), None, None, 1, 100, rid.clone()).await?;
        let mut items = resp.items;
        items.sort_by(|a, b| a.business_date.cmp(&b.business_date));
        let bytes = render_records_xlsx(&format!("NBS_日报_{month}"), &items, None, rid)?;
        Ok((format!("NBS_daily_{month}.xlsx"), bytes))
    }

    /// 导出某月正式经营月报（仅含 APPROVED/LOCKED 数据，含底部月度合计行）。
    pub async fn export_monthly_xlsx(
        db: &DatabaseConnection,
        month: &str,
        rid: Option<String>,
    ) -> Result<(String, Vec<u8>), AppError> {
        let report = ReportService::get_monthly(db, month, rid.clone()).await?;
        let bytes = render_records_xlsx(
            &format!("{} {} 月报", report.store_name, month),
            &report.items,
            Some(&report.totals),
            rid,
        )?;
        Ok((format!("NBS_monthly_{month}.xlsx"), bytes))
    }
}

fn render_records_xlsx(
    title: &str,
    items: &[DailyRecordDto],
    totals: Option<&nbs_business::application::MonthlyTotalsDto>,
    rid: Option<String>,
) -> Result<Vec<u8>, AppError> {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    let _ = sheet.set_name("营业数据");

    let title_fmt = Format::new().set_bold().set_font_size(14);
    let group_fmt = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0xDCEBFF))
        .set_border(rust_xlsxwriter::FormatBorder::Thin);
    let header_fmt = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0xF1F5F9))
        .set_border(rust_xlsxwriter::FormatBorder::Thin);
    let total_fmt = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0xFEF3C7))
        .set_border(rust_xlsxwriter::FormatBorder::Thin);
    let cell_fmt = Format::new().set_border(rust_xlsxwriter::FormatBorder::Thin);

    let err_map = |_| AppError::Internal {
        request_id: rid.clone(),
    };

    // 第 0 行标题
    sheet
        .merge_range(0, 0, 0, 35, &sanitize_excel_text(title), &title_fmt)
        .map_err(err_map)?;

    // 第 1 行分组表头
    let groups: &[(u16, u16, &str)] = &[
        (0, 2, "基础信息"),
        (3, 9, "网费总收入"),
        (10, 19, "商品收入"),
        (20, 23, "营业收入情况"),
        (24, 26, "优惠网费及总额"),
        (27, 31, "其他数据"),
        (32, 35, "数据输出"),
    ];
    for (c1, c2, label) in groups {
        let _ = sheet.merge_range(1, *c1, 1, *c2, label, &group_fmt);
    }

    let headers = [
        "营业日期",
        "状态",
        "备注",
        "网费收入三方",
        "网费收入现金",
        "网费线下收入",
        "美团",
        "抖音",
        "线上团购总额",
        "网费总收入",
        "泡面香肠纸巾",
        "零食小吃",
        "冰箱饮料",
        "自制商品",
        "普通商品总额",
        "跑腿香烟槟榔",
        "盖浇饭面条",
        "清香茶水",
        "中奖兑换停车卷",
        "商品总收入",
        "营业总收入",
        "卡券赠送金额",
        "三方合计",
        "现金应存",
        "BOSS奖励",
        "充值赠送",
        "网费总额",
        "网费消耗",
        "上机人次",
        "上机时长",
        "饮品杯数",
        "新会员",
        "点单率(%)",
        "人均时长",
        "客单价",
        "上座率(%)",
    ];
    for (col, h) in headers.iter().enumerate() {
        sheet
            .write_string_with_format(2, col as u16, *h, &header_fmt)
            .map_err(err_map)?;
        let _ = sheet.set_column_width(col as u16, 13.0);
    }

    let pct = |v: Decimal| -> String { format!("{:.2}%", v * Decimal::from(100)) };

    for (idx, d) in items.iter().enumerate() {
        let r = (idx + 3) as u32;
        let remark = d.remark.as_deref().unwrap_or("");
        let row_vals = [
            sanitize_excel_text(&d.business_date),
            sanitize_excel_text(&d.status),
            sanitize_excel_text(remark),
            d.input.net_fee_third_party.to_string(),
            d.input.net_fee_cash.to_string(),
            d.calculated.net_fee_offline.to_string(),
            d.input.meituan_amount.to_string(),
            d.input.douyin_amount.to_string(),
            d.calculated.online_group_total.to_string(),
            d.calculated.net_fee_total.to_string(),
            d.input.noodle_sausage_tissue.to_string(),
            d.input.snacks.to_string(),
            d.input.fridge_drinks.to_string(),
            d.input.homemade_goods.to_string(),
            d.calculated.normal_goods_total.to_string(),
            d.input.errand_cigarette_betelnut.to_string(),
            d.input.rice_noodles.to_string(),
            d.input.tea_water.to_string(),
            d.input.prize_parking_voucher.to_string(),
            d.calculated.goods_total.to_string(),
            d.calculated.total_revenue.to_string(),
            d.input.voucher_gift_amount.to_string(),
            d.input.third_party_total.to_string(),
            d.calculated.cash_should_deposit.to_string(),
            d.input.boss_reward.to_string(),
            d.input.recharge_gift.to_string(),
            d.calculated.net_fee_grand_total.to_string(),
            d.input.net_fee_consumption.to_string(),
            d.input.online_count.to_string(),
            d.input.online_duration.to_string(),
            d.input.drink_cups.to_string(),
            d.input.new_members.to_string(),
            pct(d.calculated.order_rate),
            d.calculated.avg_duration.to_string(),
            d.calculated.avg_spend_per_person.to_string(),
            pct(d.calculated.occupancy_rate),
        ];
        for (c, v) in row_vals.iter().enumerate() {
            sheet
                .write_string_with_format(r, c as u16, v, &cell_fmt)
                .map_err(err_map)?;
        }
    }

    if let Some(t) = totals {
        let r = (items.len() + 3) as u32;
        let tot_vals = [
            "合计".to_owned(),
            format!("{}天", items.len()),
            String::new(),
            t.net_fee_third_party.to_string(),
            t.net_fee_cash.to_string(),
            t.net_fee_offline.to_string(),
            t.meituan_amount.to_string(),
            t.douyin_amount.to_string(),
            t.online_group_total.to_string(),
            t.net_fee_total.to_string(),
            t.noodle_sausage_tissue.to_string(),
            t.snacks.to_string(),
            t.fridge_drinks.to_string(),
            t.homemade_goods.to_string(),
            t.normal_goods_total.to_string(),
            t.errand_cigarette_betelnut.to_string(),
            t.rice_noodles.to_string(),
            t.tea_water.to_string(),
            t.prize_parking_voucher.to_string(),
            t.goods_total.to_string(),
            t.total_revenue.to_string(),
            t.voucher_gift_amount.to_string(),
            t.third_party_total.to_string(),
            t.cash_should_deposit.to_string(),
            t.boss_reward.to_string(),
            t.recharge_gift.to_string(),
            t.net_fee_grand_total.to_string(),
            t.net_fee_consumption.to_string(),
            t.online_count.to_string(),
            t.online_duration.to_string(),
            t.drink_cups.to_string(),
            t.new_members.to_string(),
            pct(t.order_rate),
            t.avg_duration.to_string(),
            t.avg_spend_per_person.to_string(),
            pct(t.avg_occupancy_rate),
        ];
        for (c, v) in tot_vals.iter().enumerate() {
            sheet
                .write_string_with_format(r, c as u16, v, &total_fmt)
                .map_err(err_map)?;
        }
    }

    workbook.save_to_buffer().map_err(err_map)
}
