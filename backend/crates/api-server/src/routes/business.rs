use axum::Json;
use axum::extract::{Path, Query, State};
use chrono::{DateTime, NaiveDate, Utc};
use nbs_business::calc::{DailyCalculated, DailyRawInput, calculate_daily};
use nbs_common::AppError;
use nbs_workflow::domain::{
    DailyStatus, ReviewAction, TransitionRequest, apply_transition, ensure_can_edit,
    ensure_can_request_adjustment,
};
use rust_decimal::Decimal;
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement, TransactionTrait, Value};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::write_audit_log;
use crate::security::AuthUser;
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreItemDto {
    pub id: Uuid,
    pub store_code: String,
    pub store_name: String,
    pub seat_count: i32,
    pub status: i16,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreListResponse {
    pub items: Vec<StoreItemDto>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewRecordDto {
    pub id: Uuid,
    pub action: String,
    pub reviewer_id: Option<Uuid>,
    pub reviewer_name: Option<String>,
    pub review_comment: Option<String>,
    pub from_status: String,
    pub to_status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyRecordDto {
    pub id: Uuid,
    pub store_id: Uuid,
    pub store_name: String,
    pub seat_count: i32,
    pub business_date: String,
    pub status: String,
    pub version: i32,
    pub source_type: String,
    pub remark: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_by_name: Option<String>,
    pub submitted_by: Option<Uuid>,
    pub submitted_at: Option<DateTime<Utc>>,
    pub approved_by: Option<Uuid>,
    pub approved_by_name: Option<String>,
    pub approved_at: Option<DateTime<Utc>>,
    pub input: DailyRawInput,
    pub calculated: DailyCalculated,
    pub reviews: Vec<ReviewRecordDto>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyListResponse {
    pub items: Vec<DailyRecordDto>,
    pub total: i64,
    pub page: u64,
    pub page_size: u64,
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
#[serde(rename_all = "camelCase")]
pub struct CreateDailyRequest {
    pub store_id: Uuid,
    pub business_date: String,
    pub source_type: Option<String>,
    pub remark: Option<String>,
    pub input: DailyRawInput,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDailyRequest {
    pub version: i32,
    pub remark: Option<String>,
    pub input: DailyRawInput,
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CorrectionResponse {
    pub id: Uuid,
    pub daily_id: Uuid,
    pub status: String,
    pub reason: String,
    pub created_at: DateTime<Utc>,
}

pub fn month_bounds(month: &str) -> Option<(NaiveDate, NaiveDate)> {
    let trimmed = month.trim();
    let start = NaiveDate::parse_from_str(&format!("{trimmed}-01"), "%Y-%m-%d").ok()?;
    let (year, m) = (
        chrono::Datelike::year(&start),
        chrono::Datelike::month(&start),
    );
    let (next_year, next_month) = if m == 12 {
        (year + 1, 1)
    } else {
        (year, m + 1)
    };
    let end = NaiveDate::from_ymd_opt(next_year, next_month, 1)?;
    Some((start, end))
}

fn dec_val(v: Decimal) -> Value {
    Value::Decimal(Some(Box::new(v)))
}

fn get_dec(row: &sea_orm::QueryResult, col: &str) -> Decimal {
    row.try_get::<Decimal>("", col).unwrap_or(Decimal::ZERO)
}

pub fn parse_daily_status(raw: &str) -> DailyStatus {
    match raw {
        "PENDING_REVIEW" => DailyStatus::PendingReview,
        "REJECTED" => DailyStatus::Rejected,
        "APPROVED" => DailyStatus::Approved,
        "LOCKED" => DailyStatus::Locked,
        _ => DailyStatus::Draft,
    }
}

pub async fn load_daily_record(
    db: &sea_orm::DatabaseConnection,
    daily_id: Uuid,
    rid: Option<String>,
) -> Result<DailyRecordDto, AppError> {
    let row = db
        .query_one(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT d.id, d.store_id, s.store_name, s.seat_count, d.business_date, d.status, \
             d.version, d.source_type, d.remark, d.created_by, uc.real_name AS created_by_name, \
             uc.username AS created_by_username, d.submitted_by, d.submitted_at, d.approved_by, \
             ua.real_name AS approved_by_name, ua.username AS approved_by_username, d.approved_at, \
             d.created_at, d.updated_at, \
             COALESCE(m.net_fee_third_party, 0) AS net_fee_third_party, \
             COALESCE(m.net_fee_cash, 0) AS net_fee_cash, \
             COALESCE(m.meituan_amount, 0) AS meituan_amount, \
             COALESCE(m.douyin_amount, 0) AS douyin_amount, \
             COALESCE(m.noodle_sausage_tissue, 0) AS noodle_sausage_tissue, \
             COALESCE(m.snacks, 0) AS snacks, \
             COALESCE(m.fridge_drinks, 0) AS fridge_drinks, \
             COALESCE(m.homemade_goods, 0) AS homemade_goods, \
             COALESCE(m.errand_cigarette_betelnut, 0) AS errand_cigarette_betelnut, \
             COALESCE(m.rice_noodles, 0) AS rice_noodles, \
             COALESCE(m.tea_water, 0) AS tea_water, \
             COALESCE(m.prize_parking_voucher, 0) AS prize_parking_voucher, \
             COALESCE(m.voucher_gift_amount, 0) AS voucher_gift_amount, \
             COALESCE(m.third_party_total, 0) AS third_party_total, \
             COALESCE(m.boss_reward, 0) AS boss_reward, \
             COALESCE(m.recharge_gift, 0) AS recharge_gift, \
             COALESCE(m.consumption_amount, 0) AS consumption_amount, \
             COALESCE(m.online_count, 0) AS online_count, \
             COALESCE(m.online_duration, 0) AS online_duration, \
             COALESCE(m.drink_cups, 0) AS drink_cups, \
             COALESCE(m.new_members, 0) AS new_members, \
             m.electricity_usage \
             FROM business_daily d \
             JOIN stores s ON s.id = d.store_id \
             LEFT JOIN daily_metrics m ON m.daily_id = d.id \
             LEFT JOIN users uc ON uc.id = d.created_by \
             LEFT JOIN users ua ON ua.id = d.approved_by \
             WHERE d.id = $1",
            vec![Value::Uuid(Some(Box::new(daily_id)))],
        ))
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to query daily record");
            AppError::Internal {
                request_id: rid.clone(),
            }
        })?
        .ok_or_else(|| AppError::NotFound {
            message: "营业日报不存在".to_owned(),
            request_id: rid.clone(),
        })?;

    let seat_count: i32 = row.try_get("", "seat_count").unwrap_or(75);
    let input = DailyRawInput {
        net_fee_third_party: get_dec(&row, "net_fee_third_party"),
        net_fee_cash: get_dec(&row, "net_fee_cash"),
        meituan_amount: get_dec(&row, "meituan_amount"),
        douyin_amount: get_dec(&row, "douyin_amount"),
        noodle_sausage_tissue: get_dec(&row, "noodle_sausage_tissue"),
        snacks: get_dec(&row, "snacks"),
        fridge_drinks: get_dec(&row, "fridge_drinks"),
        homemade_goods: get_dec(&row, "homemade_goods"),
        errand_cigarette_betelnut: get_dec(&row, "errand_cigarette_betelnut"),
        rice_noodles: get_dec(&row, "rice_noodles"),
        tea_water: get_dec(&row, "tea_water"),
        prize_parking_voucher: get_dec(&row, "prize_parking_voucher"),
        voucher_gift_amount: get_dec(&row, "voucher_gift_amount"),
        third_party_total: get_dec(&row, "third_party_total"),
        boss_reward: get_dec(&row, "boss_reward"),
        recharge_gift: get_dec(&row, "recharge_gift"),
        net_fee_consumption: get_dec(&row, "consumption_amount"),
        online_count: row.try_get("", "online_count").unwrap_or(0),
        online_duration: get_dec(&row, "online_duration"),
        drink_cups: row.try_get("", "drink_cups").unwrap_or(0),
        new_members: row.try_get("", "new_members").unwrap_or(0),
        electricity_usage: row.try_get::<Decimal>("", "electricity_usage").ok(),
    };
    let calculated = calculate_daily(&input, seat_count);

    let review_rows = db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT r.id, r.action, r.reviewer_id, u.real_name, u.username, \
             r.review_comment, r.from_status, r.to_status, r.created_at \
             FROM daily_report_reviews r LEFT JOIN users u ON u.id = r.reviewer_id \
             WHERE r.daily_id = $1 ORDER BY r.created_at DESC",
            vec![Value::Uuid(Some(Box::new(daily_id)))],
        ))
        .await
        .unwrap_or_default();

    let reviews = review_rows
        .into_iter()
        .filter_map(|r| {
            let real: Option<String> = r.try_get("", "real_name").ok().flatten();
            let user: Option<String> = r.try_get("", "username").ok().flatten();
            Some(ReviewRecordDto {
                id: r.try_get("", "id").ok()?,
                action: r.try_get("", "action").unwrap_or_default(),
                reviewer_id: r.try_get("", "reviewer_id").ok().flatten(),
                reviewer_name: real.or(user),
                review_comment: r.try_get("", "review_comment").ok().flatten(),
                from_status: r.try_get("", "from_status").unwrap_or_default(),
                to_status: r.try_get("", "to_status").unwrap_or_default(),
                created_at: r.try_get("", "created_at").ok()?,
            })
        })
        .collect();

    let bdate: NaiveDate = row
        .try_get("", "business_date")
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;
    let c_real: Option<String> = row.try_get("", "created_by_name").ok().flatten();
    let c_user: Option<String> = row.try_get("", "created_by_username").ok().flatten();
    let a_real: Option<String> = row.try_get("", "approved_by_name").ok().flatten();
    let a_user: Option<String> = row.try_get("", "approved_by_username").ok().flatten();

    Ok(DailyRecordDto {
        id: daily_id,
        store_id: row
            .try_get("", "store_id")
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?,
        store_name: row.try_get("", "store_name").unwrap_or_default(),
        seat_count,
        business_date: bdate.format("%Y-%m-%d").to_string(),
        status: row.try_get("", "status").unwrap_or_default(),
        version: row.try_get("", "version").unwrap_or(1),
        source_type: row.try_get("", "source_type").unwrap_or_default(),
        remark: row.try_get("", "remark").ok().flatten(),
        created_by: row.try_get("", "created_by").ok().flatten(),
        created_by_name: c_real.or(c_user),
        submitted_by: row.try_get("", "submitted_by").ok().flatten(),
        submitted_at: row.try_get("", "submitted_at").ok().flatten(),
        approved_by: row.try_get("", "approved_by").ok().flatten(),
        approved_by_name: a_real.or(a_user),
        approved_at: row.try_get("", "approved_at").ok().flatten(),
        input,
        calculated,
        reviews,
        created_at: row
            .try_get("", "created_at")
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?,
        updated_at: row
            .try_get("", "updated_at")
            .map_err(|_| AppError::Internal { request_id: rid })?,
    })
}

async fn upsert_metrics<C: ConnectionTrait>(
    conn: &C,
    daily_id: Uuid,
    input: &DailyRawInput,
) -> Result<(), sea_orm::DbErr> {
    conn.execute(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        "INSERT INTO daily_metrics ( \
         daily_id, net_fee_third_party, net_fee_cash, meituan_amount, douyin_amount, \
         noodle_sausage_tissue, snacks, fridge_drinks, homemade_goods, \
         errand_cigarette_betelnut, rice_noodles, tea_water, prize_parking_voucher, \
         voucher_gift_amount, third_party_total, boss_reward, recharge_gift, \
         consumption_amount, online_count, online_duration, drink_cups, new_members, electricity_usage, updated_at \
         ) VALUES ( \
         $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,NOW() \
         ) ON CONFLICT (daily_id) DO UPDATE SET \
         net_fee_third_party=EXCLUDED.net_fee_third_party, \
         net_fee_cash=EXCLUDED.net_fee_cash, \
         meituan_amount=EXCLUDED.meituan_amount, \
         douyin_amount=EXCLUDED.douyin_amount, \
         noodle_sausage_tissue=EXCLUDED.noodle_sausage_tissue, \
         snacks=EXCLUDED.snacks, \
         fridge_drinks=EXCLUDED.fridge_drinks, \
         homemade_goods=EXCLUDED.homemade_goods, \
         errand_cigarette_betelnut=EXCLUDED.errand_cigarette_betelnut, \
         rice_noodles=EXCLUDED.rice_noodles, \
         tea_water=EXCLUDED.tea_water, \
         prize_parking_voucher=EXCLUDED.prize_parking_voucher, \
         voucher_gift_amount=EXCLUDED.voucher_gift_amount, \
         third_party_total=EXCLUDED.third_party_total, \
         boss_reward=EXCLUDED.boss_reward, \
         recharge_gift=EXCLUDED.recharge_gift, \
         consumption_amount=EXCLUDED.consumption_amount, \
         online_count=EXCLUDED.online_count, \
         online_duration=EXCLUDED.online_duration, \
         drink_cups=EXCLUDED.drink_cups, \
         new_members=EXCLUDED.new_members, \
         electricity_usage=EXCLUDED.electricity_usage, \
         updated_at=NOW()",
        vec![
            Value::Uuid(Some(Box::new(daily_id))),
            dec_val(input.net_fee_third_party),
            dec_val(input.net_fee_cash),
            dec_val(input.meituan_amount),
            dec_val(input.douyin_amount),
            dec_val(input.noodle_sausage_tissue),
            dec_val(input.snacks),
            dec_val(input.fridge_drinks),
            dec_val(input.homemade_goods),
            dec_val(input.errand_cigarette_betelnut),
            dec_val(input.rice_noodles),
            dec_val(input.tea_water),
            dec_val(input.prize_parking_voucher),
            dec_val(input.voucher_gift_amount),
            dec_val(input.third_party_total),
            dec_val(input.boss_reward),
            dec_val(input.recharge_gift),
            dec_val(input.net_fee_consumption),
            Value::Int(Some(input.online_count.max(0))),
            dec_val(input.online_duration),
            Value::Int(Some(input.drink_cups.max(0))),
            Value::Int(Some(input.new_members.max(0))),
            Value::Decimal(input.electricity_usage.map(Box::new)),
        ],
    ))
    .await?;
    Ok(())
}

pub async fn list_stores(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> Result<Json<StoreListResponse>, AppError> {
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or(AppError::Internal {
        request_id: rid.clone(),
    })?;

    let rows = db
        .query_all(Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT id, store_code, store_name, seat_count, status FROM stores ORDER BY store_code"
                .to_owned(),
        ))
        .await
        .map_err(|_| AppError::Internal { request_id: rid })?;

    let items = rows
        .into_iter()
        .filter_map(|r| {
            Some(StoreItemDto {
                id: r.try_get("", "id").ok()?,
                store_code: r.try_get("", "store_code").ok()?,
                store_name: r.try_get("", "store_name").ok()?,
                seat_count: r.try_get("", "seat_count").unwrap_or(75),
                status: r.try_get("", "status").unwrap_or(1),
            })
        })
        .collect();

    Ok(Json(StoreListResponse { items }))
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
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or(AppError::Internal {
        request_id: rid.clone(),
    })?;

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(31).clamp(1, 100);
    let offset = ((page - 1) * page_size) as i64;

    let mut clauses = Vec::new();
    let mut vals: Vec<Value> = Vec::new();
    let mut idx = 1;

    if let Some(m) = query.month.as_deref().filter(|s| !s.trim().is_empty())
        && let Some((start, end)) = month_bounds(m)
    {
        clauses.push(format!(
            "business_date >= ${idx} AND business_date < ${}",
            idx + 1
        ));
        vals.push(Value::ChronoDate(Some(Box::new(start))));
        vals.push(Value::ChronoDate(Some(Box::new(end))));
        idx += 2;
    }

    if let Some(st) = query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        clauses.push(format!("status = ${idx}"));
        vals.push(Value::String(Some(Box::new(st.to_ascii_uppercase()))));
        idx += 1;
    }

    if let Some(sid) = query.store_id {
        clauses.push(format!("store_id = ${idx}"));
        vals.push(Value::Uuid(Some(Box::new(sid))));
        idx += 1;
    }

    let where_sql = if clauses.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", clauses.join(" AND "))
    };

    let cnt_sql = format!("SELECT COUNT(*)::BIGINT AS cnt FROM business_daily {where_sql}");
    let total = db
        .query_one(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            cnt_sql,
            vals.clone(),
        ))
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?
        .and_then(|r| r.try_get::<i64>("", "cnt").ok())
        .unwrap_or(0);

    let list_sql = format!(
        "SELECT id FROM business_daily {where_sql} ORDER BY business_date DESC LIMIT ${idx} OFFSET ${}",
        idx + 1
    );
    vals.push(Value::BigInt(Some(page_size as i64)));
    vals.push(Value::BigInt(Some(offset)));

    let rows = db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            list_sql,
            vals,
        ))
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        if let Ok(id) = row.try_get::<Uuid>("", "id")
            && let Ok(dto) = load_daily_record(db, id, rid.clone()).await
        {
            items.push(dto);
        }
    }

    Ok(Json(DailyListResponse {
        items,
        total,
        page,
        page_size,
    }))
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
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or(AppError::Internal {
        request_id: rid.clone(),
    })?;
    Ok(Json(load_daily_record(db, id, rid).await?))
}

pub async fn create_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(body): Json<CreateDailyRequest>,
) -> Result<Json<DailyRecordDto>, AppError> {
    auth_user.require_permission("business:daily:create")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or(AppError::Internal {
        request_id: rid.clone(),
    })?;

    let business_date =
        NaiveDate::parse_from_str(body.business_date.trim(), "%Y-%m-%d").map_err(|_| {
            AppError::BadRequest {
                code: "INVALID_DATE".to_owned(),
                message: "营业日期格式须为 YYYY-MM-DD".to_owned(),
                request_id: rid.clone(),
            }
        })?;

    let source_type = match body
        .source_type
        .as_deref()
        .unwrap_or("ADMIN_WEB")
        .to_ascii_uppercase()
        .as_str()
    {
        "MINI_PROGRAM" => "MINI_PROGRAM",
        "EXCEL_IMPORT" => "EXCEL_IMPORT",
        "SYSTEM_CALCULATION" => "SYSTEM_CALCULATION",
        _ => "ADMIN_WEB",
    };

    let txn = db.begin().await.map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let daily_id = Uuid::new_v4();
    let ins = txn
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO business_daily \
             (id, store_id, business_date, status, version, source_type, remark, created_by) \
             VALUES ($1, $2, $3, 'DRAFT', 1, $4, $5, $6)",
            vec![
                Value::Uuid(Some(Box::new(daily_id))),
                Value::Uuid(Some(Box::new(body.store_id))),
                Value::ChronoDate(Some(Box::new(business_date))),
                Value::String(Some(Box::new(source_type.to_owned()))),
                Value::String(
                    body.remark
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|s| Box::new(s.to_owned())),
                ),
                Value::Uuid(Some(Box::new(auth_user.id))),
            ],
        ))
        .await;

    if let Err(err) = ins {
        let _ = txn.rollback().await;
        if err.to_string().contains("duplicate key") || err.to_string().contains("unique") {
            return Err(AppError::Conflict {
                code: "DAILY_ALREADY_EXISTS".to_owned(),
                message: "该门店该营业日期已存在日报，请勿重复创建".to_owned(),
                request_id: rid,
            });
        }
        return Err(AppError::BadRequest {
            code: "CREATE_DAILY_FAILED".to_owned(),
            message: "创建日报失败，请检查门店与日期参数".to_owned(),
            request_id: rid,
        });
    }

    upsert_metrics(&txn, daily_id, &body.input)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to insert daily_metrics");
            AppError::Internal {
                request_id: rid.clone(),
            }
        })?;

    write_audit_log(
        &txn,
        Some(auth_user.id),
        "DAILY_CREATE",
        "business_daily",
        Some(&daily_id.to_string()),
        rid.as_deref(),
        None,
        Some(json!({ "businessDate": body.business_date, "sourceType": source_type })),
    )
    .await;

    txn.commit().await.map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    Ok(Json(load_daily_record(db, daily_id, rid).await?))
}

pub async fn update_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateDailyRequest>,
) -> Result<Json<DailyRecordDto>, AppError> {
    auth_user.require_permission("business:daily:update")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or(AppError::Internal {
        request_id: rid.clone(),
    })?;

    let before = load_daily_record(db, id, rid.clone()).await?;
    let current_status = parse_daily_status(&before.status);
    ensure_can_edit(
        current_status,
        before.version.max(0) as u32,
        body.version.max(0) as u32,
    )
    .map_err(|e| e.to_app_error(rid.clone()))?;

    let txn = db.begin().await.map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let res = txn
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE business_daily SET remark = $1, version = version + 1, updated_at = NOW() \
             WHERE id = $2 AND version = $3",
            vec![
                Value::String(
                    body.remark
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|s| Box::new(s.to_owned())),
                ),
                Value::Uuid(Some(Box::new(id))),
                Value::Int(Some(body.version)),
            ],
        ))
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

    if res.rows_affected() == 0 {
        let _ = txn.rollback().await;
        return Err(AppError::Conflict {
            code: "VERSION_CONFLICT".to_owned(),
            message: "数据版本已变更，请刷新后重试".to_owned(),
            request_id: rid,
        });
    }

    upsert_metrics(&txn, id, &body.input).await.map_err(|e| {
        tracing::error!(error = %e, "failed to update daily_metrics");
        AppError::Internal {
            request_id: rid.clone(),
        }
    })?;

    write_audit_log(
        &txn,
        Some(auth_user.id),
        "DAILY_UPDATE",
        "business_daily",
        Some(&id.to_string()),
        rid.as_deref(),
        Some(json!({ "totalRevenue": before.calculated.total_revenue.to_string() })),
        Some(json!({ "netFeeCash": body.input.net_fee_cash.to_string() })),
    )
    .await;

    txn.commit().await.map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    Ok(Json(load_daily_record(db, id, rid).await?))
}

async fn perform_workflow_action(
    state: AppState,
    auth_user: AuthUser,
    id: Uuid,
    action: ReviewAction,
    body: WorkflowActionRequest,
    required_perm: &str,
) -> Result<Json<DailyRecordDto>, AppError> {
    auth_user.require_permission(required_perm)?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or(AppError::Internal {
        request_id: rid.clone(),
    })?;

    let before = load_daily_record(db, id, rid.clone()).await?;
    let current_status = parse_daily_status(&before.status);
    let actor_str = auth_user.id.to_string();
    let owner_str = before.created_by.map(|u| u.to_string());
    let submitted_str = before.submitted_by.map(|u| u.to_string());

    let req = TransitionRequest {
        current_status,
        current_version: before.version.max(0) as u32,
        expected_version: body.version.max(0) as u32,
        action,
        actor_user_id: &actor_str,
        owner_user_id: owner_str.as_deref().unwrap_or(""),
        submitted_by_user_id: submitted_str.as_deref(),
        review_comment: body.comment.as_deref(),
    };

    let outcome = apply_transition(&req).map_err(|e| e.to_app_error(rid.clone()))?;
    let to_status = outcome.to_status.as_str();
    let action_str = action.as_str();

    let txn = db.begin().await.map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let update_sql = match action {
        ReviewAction::Submit => {
            "UPDATE business_daily SET status = $1, version = version + 1, \
             submitted_by = $2, submitted_at = NOW(), updated_at = NOW() \
             WHERE id = $3 AND version = $4"
        }
        ReviewAction::Approve => {
            "UPDATE business_daily SET status = $1, version = version + 1, \
             approved_by = $2, approved_at = NOW(), updated_at = NOW() \
             WHERE id = $3 AND version = $4"
        }
        _ => {
            "UPDATE business_daily SET status = $1, version = version + 1, updated_at = NOW() \
             WHERE id = $3 AND version = $4"
        }
    };

    let res = txn
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            update_sql,
            vec![
                Value::String(Some(Box::new(to_status.to_owned()))),
                Value::Uuid(Some(Box::new(auth_user.id))),
                Value::Uuid(Some(Box::new(id))),
                Value::Int(Some(body.version)),
            ],
        ))
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

    if res.rows_affected() == 0 {
        let _ = txn.rollback().await;
        return Err(AppError::Conflict {
            code: "VERSION_CONFLICT".to_owned(),
            message: "状态或版本已变更，请刷新后重试".to_owned(),
            request_id: rid,
        });
    }

    txn.execute(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        "INSERT INTO daily_report_reviews \
         (daily_id, action, reviewer_id, review_comment, from_status, to_status) \
         VALUES ($1, $2, $3, $4, $5, $6)",
        vec![
            Value::Uuid(Some(Box::new(id))),
            Value::String(Some(Box::new(action_str.to_owned()))),
            Value::Uuid(Some(Box::new(auth_user.id))),
            Value::String(
                body.comment
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| Box::new(s.to_owned())),
            ),
            Value::String(Some(Box::new(before.status.clone()))),
            Value::String(Some(Box::new(to_status.to_owned()))),
        ],
    ))
    .await
    .map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    write_audit_log(
        &txn,
        Some(auth_user.id),
        &format!("DAILY_{action_str}"),
        "business_daily",
        Some(&id.to_string()),
        rid.as_deref(),
        Some(json!({ "status": before.status, "version": before.version })),
        Some(json!({ "status": to_status, "comment": body.comment })),
    )
    .await;

    txn.commit().await.map_err(|_| AppError::Internal {
        request_id: rid.clone(),
    })?;

    Ok(Json(load_daily_record(db, id, rid).await?))
}

pub async fn submit_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<WorkflowActionRequest>,
) -> Result<Json<DailyRecordDto>, AppError> {
    perform_workflow_action(
        state,
        auth_user,
        id,
        ReviewAction::Submit,
        body,
        "business:daily:submit",
    )
    .await
}

pub async fn withdraw_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<WorkflowActionRequest>,
) -> Result<Json<DailyRecordDto>, AppError> {
    perform_workflow_action(
        state,
        auth_user,
        id,
        ReviewAction::Withdraw,
        body,
        "business:daily:withdraw",
    )
    .await
}

pub async fn approve_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<WorkflowActionRequest>,
) -> Result<Json<DailyRecordDto>, AppError> {
    perform_workflow_action(
        state,
        auth_user,
        id,
        ReviewAction::Approve,
        body,
        "business:daily:approve",
    )
    .await
}

pub async fn reject_daily(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<WorkflowActionRequest>,
) -> Result<Json<DailyRecordDto>, AppError> {
    perform_workflow_action(
        state,
        auth_user,
        id,
        ReviewAction::Reject,
        body,
        "business:daily:reject",
    )
    .await
}

pub async fn request_correction(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<CreateCorrectionRequest>,
) -> Result<Json<CorrectionResponse>, AppError> {
    auth_user.require_permission("business:daily:correct")?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or(AppError::Internal {
        request_id: rid.clone(),
    })?;

    let reason = body.reason.trim();
    if reason.is_empty() {
        return Err(AppError::BadRequest {
            code: "REASON_REQUIRED".to_owned(),
            message: "更正申请必须填写原因".to_owned(),
            request_id: rid,
        });
    }

    let before = load_daily_record(db, id, rid.clone()).await?;
    let status = parse_daily_status(&before.status);
    ensure_can_request_adjustment(status).map_err(|e| e.to_app_error(rid.clone()))?;

    let adj_id = Uuid::new_v4();
    let before_json = serde_json::to_value(&before.input).unwrap_or_else(|_| json!({}));
    let after_json = serde_json::to_value(&body.input).unwrap_or_else(|_| json!({}));

    let row = db
        .query_one(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO report_adjustments \
             (id, daily_id, requested_by, reason, before_data, after_data, status) \
             VALUES ($1, $2, $3, $4, $5, $6, 'PENDING') RETURNING created_at",
            vec![
                Value::Uuid(Some(Box::new(adj_id))),
                Value::Uuid(Some(Box::new(id))),
                Value::Uuid(Some(Box::new(auth_user.id))),
                Value::String(Some(Box::new(reason.to_owned()))),
                Value::Json(Some(Box::new(before_json))),
                Value::Json(Some(Box::new(after_json))),
            ],
        ))
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

    write_audit_log(
        db,
        Some(auth_user.id),
        "DAILY_CORRECTION_REQUEST",
        "report_adjustment",
        Some(&adj_id.to_string()),
        rid.as_deref(),
        Some(json!({ "dailyId": id })),
        Some(json!({ "reason": reason })),
    )
    .await;

    let created_at = row
        .and_then(|r| r.try_get::<DateTime<Utc>>("", "created_at").ok())
        .unwrap_or_else(Utc::now);

    Ok(Json(CorrectionResponse {
        id: adj_id,
        daily_id: id,
        status: "PENDING".to_owned(),
        reason: reason.to_owned(),
        created_at,
    }))
}

pub async fn get_daily_reviews(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<ReviewRecordDto>>, AppError> {
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or(AppError::Internal {
        request_id: rid.clone(),
    })?;
    let dto = load_daily_record(db, id, rid).await?;
    Ok(Json(dto.reviews))
}
