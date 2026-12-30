//! business Application Service（等价于 Java @Service：业务编排、事务、报表计算、审计）。

use app_core::entities::{business_daily, daily_report_reviews, report_adjustments};
use audit::application::AuditService;
use audit::infrastructure::NewAuditLog;
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use common::AppError;
use rust_decimal::{Decimal, RoundingStrategy};
use sea_orm::{DatabaseConnection, Set, TransactionTrait};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;
use workflow::application::{BIZ_TYPE_BUSINESS_DAILY, WorkflowService};
use workflow::domain::{
    DailyStatus, ReviewAction, TransitionRequest, apply_transition, ensure_can_edit,
    ensure_can_request_adjustment,
};

use crate::calc::{DailyCalculated, DailyRawInput, calculate_daily_with_hours};
use crate::domain::{
    DailyRecordStatus, HistoricalVerificationStatus, ReportInclusionInput,
    is_eligible_for_formal_report, validate_raw_input,
};
use crate::infrastructure::{DailyRepository, StoreRepository};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreItemDto {
    pub id: Uuid,
    pub store_code: String,
    pub store_name: String,
    pub seat_count: i32,
    pub daily_open_hours: i16,
    pub meter_multiplier: Decimal,
    pub electricity_unit_price: Decimal,
    pub ota_commission_rate: Decimal,
    pub status: i16,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreListResponse {
    pub items: Vec<StoreItemDto>,
}

#[derive(Debug, Clone, Serialize)]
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

#[derive(Debug, Clone, Serialize)]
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyListResponse {
    pub items: Vec<DailyRecordDto>,
    pub total: i64,
    pub page: u64,
    pub page_size: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDailyCmd {
    pub store_id: Uuid,
    pub business_date: String,
    pub source_type: Option<String>,
    pub remark: Option<String>,
    pub input: DailyRawInput,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDailyCmd {
    pub version: i32,
    pub remark: Option<String>,
    pub input: DailyRawInput,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CorrectionResponse {
    pub id: Uuid,
    pub daily_id: Uuid,
    pub status: String,
    pub reason: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentItemDto {
    pub id: Uuid,
    pub daily_id: Uuid,
    pub business_date: Option<String>,
    pub requested_by: Option<Uuid>,
    pub requested_by_name: Option<String>,
    pub approved_by: Option<Uuid>,
    pub approved_by_name: Option<String>,
    pub reason: String,
    pub before_data: serde_json::Value,
    pub after_data: serde_json::Value,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub approved_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentListResponse {
    pub items: Vec<AdjustmentItemDto>,
}

fn ensure_can_decide_adjustment(
    status: &str,
    requested_by: Option<Uuid>,
    actor_id: Uuid,
    rid: Option<String>,
) -> Result<(), AppError> {
    if requested_by == Some(actor_id) {
        return Err(AppError::Forbidden { request_id: rid });
    }
    if status != "PENDING" {
        return Err(AppError::Conflict {
            code: "ADJUSTMENT_STATUS_CONFLICT".to_owned(),
            message: "仅 PENDING 状态的更正申请可审批或驳回".to_owned(),
            request_id: rid,
        });
    }
    Ok(())
}

fn parse_adjustment_after_data(
    after_data: &serde_json::Value,
    rid: Option<String>,
) -> Result<DailyRawInput, AppError> {
    serde_json::from_value::<DailyRawInput>(after_data.clone()).map_err(|_| AppError::BadRequest {
        code: "INVALID_ADJUSTMENT_DATA".to_owned(),
        message: "更正申请目标数据格式非法，无法应用".to_owned(),
        request_id: rid,
    })
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyTotalsDto {
    pub net_fee_third_party: Decimal,
    pub net_fee_cash: Decimal,
    pub net_fee_offline: Decimal,
    pub meituan_amount: Decimal,
    pub douyin_amount: Decimal,
    pub online_group_total: Decimal,
    pub net_fee_total: Decimal,
    pub noodle_sausage_tissue: Decimal,
    pub snacks: Decimal,
    pub fridge_drinks: Decimal,
    pub homemade_goods: Decimal,
    pub fried_rice_bowls: Decimal,
    pub ice_cream: Decimal,
    pub errand_cigarette_betelnut: Decimal,
    pub water_bar_tea: Decimal,
    pub goods_prize: Decimal,
    pub goods_voucher_deduction: Decimal,
    pub custom_peripherals: Decimal,
    pub normal_goods_total: Decimal,
    pub goods_total: Decimal,
    pub total_revenue: Decimal,
    pub voucher_gift_amount: Decimal,
    pub third_party_total: Decimal,
    pub cash_should_deposit: Decimal,
    pub boss_reward: Decimal,
    pub recharge_gift: Decimal,
    pub net_fee_grand_total: Decimal,
    pub net_fee_consumption: Decimal,
    pub online_count: i64,
    pub online_duration: Decimal,
    pub drink_cups: i64,
    pub new_members: i64,
    pub electricity_usage: Decimal,
    pub electricity_per_seat_day: Decimal,
    pub electricity_per_seat_hour: Decimal,
    pub order_rate: Decimal,
    pub avg_duration: Decimal,
    pub avg_spend_per_person: Decimal,
    pub avg_occupancy_rate: Decimal,
    pub avg_revenue_per_seat: Decimal,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyReportResponse {
    pub month: String,
    pub store_name: String,
    pub seat_count: i32,
    pub approved_days: usize,
    pub pending_days: usize,
    pub draft_or_rejected_days: usize,
    pub items: Vec<DailyRecordDto>,
    pub totals: MonthlyTotalsDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendPointDto {
    pub business_date: String,
    pub total_revenue: Decimal,
    pub net_fee_total: Decimal,
    pub goods_total: Decimal,
    pub occupancy_rate: Decimal,
    pub online_count: i32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewResponse {
    pub month: String,
    pub store_id: Option<Uuid>,
    pub store_name: String,
    pub seat_count: i32,
    pub approved_days: usize,
    pub pending_days: usize,
    pub total_revenue: Decimal,
    pub net_fee_total: Decimal,
    pub goods_total: Decimal,
    pub cash_should_deposit: Decimal,
    pub net_fee_consumption: Decimal,
    pub online_count: i64,
    pub online_duration: Decimal,
    pub new_members: i64,
    pub electricity_usage: Decimal,
    pub avg_electricity_per_seat_day: Decimal,
    pub avg_order_rate: Decimal,
    pub avg_duration: Decimal,
    pub avg_spend_per_person: Decimal,
    pub avg_occupancy_rate: Decimal,
    pub avg_revenue_per_seat: Decimal,
    pub trends: Vec<TrendPointDto>,
    pub pending_reviews: Vec<DailyRecordDto>,
}

pub fn month_bounds(month: &str) -> Option<(NaiveDate, NaiveDate)> {
    let trimmed = month.trim();
    let start = NaiveDate::parse_from_str(&format!("{trimmed}-01"), "%Y-%m-%d").ok()?;
    let (year, m) = (start.year(), start.month());
    let (next_year, next_month) = if m == 12 {
        (year + 1, 1)
    } else {
        (year, m + 1)
    };
    let end = NaiveDate::from_ymd_opt(next_year, next_month, 1)?;
    Some((start, end))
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

fn normalize_opt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn metrics_to_input(m: Option<app_core::entities::daily_metrics::Model>) -> DailyRawInput {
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
            fried_rice_bowls: m.fried_rice_bowls,
            ice_cream: m.ice_cream,
            errand_cigarette_betelnut: m.errand_cigarette_betelnut,
            water_bar_tea: m.water_bar_tea,
            goods_prize: m.goods_prize,
            goods_voucher_deduction: m.goods_voucher_deduction,
            custom_peripherals: m.custom_peripherals,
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
            fried_rice_bowls: Decimal::ZERO,
            ice_cream: Decimal::ZERO,
            errand_cigarette_betelnut: Decimal::ZERO,
            water_bar_tea: Decimal::ZERO,
            goods_prize: Decimal::ZERO,
            goods_voucher_deduction: Decimal::ZERO,
            custom_peripherals: Decimal::ZERO,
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

pub struct BusinessService;

impl BusinessService {
    pub async fn list_stores(
        db: &DatabaseConnection,
        rid: Option<String>,
    ) -> Result<StoreListResponse, AppError> {
        let rows = StoreRepository::list_all(db)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;
        Ok(StoreListResponse {
            items: rows
                .into_iter()
                .map(|s| StoreItemDto {
                    id: s.id,
                    store_code: s.store_code,
                    store_name: s.store_name,
                    seat_count: s.seat_count,
                    daily_open_hours: s.daily_open_hours,
                    meter_multiplier: s.meter_multiplier,
                    electricity_unit_price: s.electricity_unit_price,
                    ota_commission_rate: s.ota_commission_rate,
                    status: s.status,
                })
                .collect(),
        })
    }

    pub async fn get_daily(
        db: &DatabaseConnection,
        id: Uuid,
        rid: Option<String>,
    ) -> Result<DailyRecordDto, AppError> {
        let daily = DailyRepository::find_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "营业日报不存在".to_owned(),
                request_id: rid.clone(),
            })?;
        Self::hydrate_daily(db, daily, rid).await
    }

    async fn hydrate_daily(
        db: &DatabaseConnection,
        daily: business_daily::Model,
        rid: Option<String>,
    ) -> Result<DailyRecordDto, AppError> {
        let store = StoreRepository::find_by_id(db, daily.store_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let store_name = store
            .as_ref()
            .map_or_else(String::new, |s| s.store_name.clone());
        let seat_count = store.as_ref().map_or(87, |s| s.seat_count);
        let daily_open_hours = store.as_ref().map_or(24, |s| i32::from(s.daily_open_hours));

        let metrics = DailyRepository::find_metrics(db, daily.id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let input = metrics_to_input(metrics);
        let calculated = calculate_daily_with_hours(&input, seat_count, daily_open_hours);

        let review_rows = DailyRepository::list_reviews(db, daily.id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let mut user_ids: Vec<Uuid> = Vec::new();
        if let Some(u) = daily.created_by {
            user_ids.push(u);
        }
        if let Some(u) = daily.approved_by {
            user_ids.push(u);
        }
        for r in &review_rows {
            if let Some(u) = r.reviewer_id {
                user_ids.push(u);
            }
        }
        let name_map = DailyRepository::load_display_names(db, user_ids)
            .await
            .unwrap_or_default();

        let reviews = review_rows
            .into_iter()
            .map(|r| ReviewRecordDto {
                id: r.id,
                action: r.action,
                reviewer_id: r.reviewer_id,
                reviewer_name: r.reviewer_id.and_then(|u| name_map.get(&u).cloned()),
                review_comment: r.review_comment,
                from_status: r.from_status,
                to_status: r.to_status,
                created_at: r.created_at,
            })
            .collect();

        Ok(DailyRecordDto {
            id: daily.id,
            store_id: daily.store_id,
            store_name,
            seat_count,
            business_date: daily.business_date.format("%Y-%m-%d").to_string(),
            status: daily.status,
            version: daily.version,
            source_type: daily.source_type,
            remark: daily.remark,
            created_by: daily.created_by,
            created_by_name: daily.created_by.and_then(|u| name_map.get(&u).cloned()),
            submitted_by: daily.submitted_by,
            submitted_at: daily.submitted_at,
            approved_by: daily.approved_by,
            approved_by_name: daily.approved_by.and_then(|u| name_map.get(&u).cloned()),
            approved_at: daily.approved_at,
            input,
            calculated,
            reviews,
            created_at: daily.created_at,
            updated_at: daily.updated_at,
        })
    }

    pub async fn list_dailies(
        db: &DatabaseConnection,
        month: Option<&str>,
        status: Option<&str>,
        store_id: Option<Uuid>,
        page: u64,
        page_size: u64,
        rid: Option<String>,
    ) -> Result<DailyListResponse, AppError> {
        Self::list_dailies_scoped(db, month, status, store_id, page, page_size, rid, None).await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn list_dailies_scoped(
        db: &DatabaseConnection,
        month: Option<&str>,
        status: Option<&str>,
        store_id: Option<Uuid>,
        page: u64,
        page_size: u64,
        rid: Option<String>,
        allowed_created_by: Option<Uuid>,
    ) -> Result<DailyListResponse, AppError> {
        let page = page.max(1);
        let page_size = page_size.clamp(1, 100);
        let date_range = month
            .filter(|s| !s.trim().is_empty())
            .and_then(month_bounds);

        let (rows, total) = DailyRepository::list_page_scoped(
            db,
            date_range,
            status,
            store_id,
            allowed_created_by,
            page,
            page_size,
        )
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            items.push(Self::hydrate_daily(db, row, rid.clone()).await?);
        }

        Ok(DailyListResponse {
            items,
            total,
            page,
            page_size,
        })
    }

    pub async fn create_daily(
        db: &DatabaseConnection,
        actor_id: Uuid,
        cmd: CreateDailyCmd,
        rid: Option<String>,
    ) -> Result<DailyRecordDto, AppError> {
        let business_date = NaiveDate::parse_from_str(cmd.business_date.trim(), "%Y-%m-%d")
            .map_err(|_| AppError::BadRequest {
                code: "INVALID_DATE".to_owned(),
                message: "营业日期格式须为 YYYY-MM-DD".to_owned(),
                request_id: rid.clone(),
            })?;
        validate_raw_input(&cmd.input).map_err(|e| e.to_app_error(rid.clone()))?;

        let source_type = match cmd
            .source_type
            .as_deref()
            .unwrap_or("ADMIN_WEB")
            .to_ascii_uppercase()
            .as_str()
        {
            "MINI_PROGRAM" => "MINI_PROGRAM",
            "SYSTEM_CALCULATION" => "SYSTEM_CALCULATION",
            _ => "ADMIN_WEB",
        };

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;
        let daily_id = Uuid::new_v4();
        let now = Utc::now();

        let active = business_daily::ActiveModel {
            id: Set(daily_id),
            store_id: Set(cmd.store_id),
            business_date: Set(business_date),
            status: Set("DRAFT".to_owned()),
            version: Set(1),
            source_type: Set(source_type.to_owned()),
            remark: Set(normalize_opt(cmd.remark.as_deref())),
            created_by: Set(Some(actor_id)),
            submitted_by: Set(None),
            submitted_at: Set(None),
            approved_by: Set(None),
            approved_at: Set(None),
            locked_at: Set(None),
            created_at: Set(now),
            updated_at: Set(now),
        };

        if let Err(err) = DailyRepository::insert_daily(&txn, active).await {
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

        DailyRepository::upsert_metrics(&txn, daily_id, &cmd.input)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let did_str = daily_id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "DAILY_CREATE",
                resource_type: "business_daily",
                resource_id: Some(&did_str),
                request_id: rid.as_deref(),
                before_data: None,
                after_data: Some(
                    json!({ "businessDate": cmd.business_date, "sourceType": source_type }),
                ),
            },
        )
        .await;

        txn.commit().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        Self::get_daily(db, daily_id, rid).await
    }

    pub async fn update_daily(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        cmd: UpdateDailyCmd,
        rid: Option<String>,
    ) -> Result<DailyRecordDto, AppError> {
        let before = Self::get_daily(db, id, rid.clone()).await?;
        let current_status = parse_daily_status(&before.status);
        ensure_can_edit(
            current_status,
            before.version.max(0) as u32,
            cmd.version.max(0) as u32,
        )
        .map_err(|e| e.to_app_error(rid.clone()))?;
        validate_raw_input(&cmd.input).map_err(|e| e.to_app_error(rid.clone()))?;

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let affected = DailyRepository::update_remark_with_version(
            &txn,
            id,
            cmd.version,
            normalize_opt(cmd.remark.as_deref()),
        )
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        if affected == 0 {
            let _ = txn.rollback().await;
            return Err(AppError::Conflict {
                code: "VERSION_CONFLICT".to_owned(),
                message: "数据版本已变更，请刷新后重试".to_owned(),
                request_id: rid,
            });
        }

        DailyRepository::upsert_metrics(&txn, id, &cmd.input)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let did_str = id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "DAILY_UPDATE",
                resource_type: "business_daily",
                resource_id: Some(&did_str),
                request_id: rid.as_deref(),
                before_data: Some(
                    json!({ "totalRevenue": before.calculated.total_revenue.to_string() }),
                ),
                after_data: Some(json!({ "netFeeCash": cmd.input.net_fee_cash.to_string() })),
            },
        )
        .await;

        txn.commit().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        Self::get_daily(db, id, rid).await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn apply_workflow_action(
        db: &DatabaseConnection,
        actor_id: Uuid,
        role_codes: &[String],
        id: Uuid,
        expected_version: i32,
        action: ReviewAction,
        comment: Option<&str>,
        rid: Option<String>,
    ) -> Result<DailyRecordDto, AppError> {
        let before = Self::get_daily(db, id, rid.clone()).await?;
        let current_status = parse_daily_status(&before.status);
        let actor_str = actor_id.to_string();
        let owner_str = before.created_by.map(|u| u.to_string());
        let submitted_str = before.submitted_by.map(|u| u.to_string());

        let outcome = apply_transition(&TransitionRequest {
            current_status,
            current_version: before.version.max(0) as u32,
            expected_version: expected_version.max(0) as u32,
            action,
            actor_user_id: &actor_str,
            owner_user_id: owner_str.as_deref().unwrap_or(""),
            submitted_by_user_id: submitted_str.as_deref(),
            review_comment: comment,
        })
        .map_err(|e| e.to_app_error(rid.clone()))?;

        let default_to_status = outcome.to_status.as_str();
        let action_str = action.as_str();

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let wf_advance = match action {
            ReviewAction::Approve => {
                WorkflowService::advance_running_instance_in_txn(
                    &txn,
                    BIZ_TYPE_BUSINESS_DAILY,
                    id,
                    actor_id,
                    role_codes,
                    true,
                    comment,
                    rid.clone(),
                )
                .await?
            }
            ReviewAction::Reject => {
                WorkflowService::advance_running_instance_in_txn(
                    &txn,
                    BIZ_TYPE_BUSINESS_DAILY,
                    id,
                    actor_id,
                    role_codes,
                    false,
                    comment,
                    rid.clone(),
                )
                .await?
            }
            _ => None,
        };

        let to_status = match &wf_advance {
            Some(adv) if adv.instance_status == "RUNNING" => "PENDING_REVIEW",
            Some(adv) if adv.instance_status == "APPROVED" => "APPROVED",
            Some(adv) if adv.instance_status == "REJECTED" => "REJECTED",
            _ => default_to_status,
        };

        let affected = DailyRepository::update_status_with_version(
            &txn,
            id,
            expected_version,
            to_status,
            actor_id,
            action_str,
        )
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        if affected == 0 {
            let _ = txn.rollback().await;
            return Err(AppError::Conflict {
                code: "VERSION_CONFLICT".to_owned(),
                message: "状态或版本已变更，请刷新后重试".to_owned(),
                request_id: rid,
            });
        }

        if action == ReviewAction::Submit {
            WorkflowService::start_instance_in_txn(
                &txn,
                BIZ_TYPE_BUSINESS_DAILY,
                id,
                Some(before.store_id),
                actor_id,
                rid.clone(),
            )
            .await?;
        } else if action == ReviewAction::Withdraw {
            WorkflowService::withdraw_instance_in_txn(
                &txn,
                BIZ_TYPE_BUSINESS_DAILY,
                id,
                comment,
                rid.clone(),
            )
            .await?;
        }

        let review_comment = match &wf_advance {
            Some(adv) if adv.instance_status == "RUNNING" => Some(match &adv.next_node_name {
                Some(next) => format!("当前节点通过，已流转至：{next}"),
                None => "当前会签节点已确认，等待其他审批人".to_owned(),
            }),
            _ => normalize_opt(comment),
        };

        let review = daily_report_reviews::ActiveModel {
            id: Set(Uuid::new_v4()),
            daily_id: Set(id),
            action: Set(action_str.to_owned()),
            reviewer_id: Set(Some(actor_id)),
            review_comment: Set(review_comment),
            from_status: Set(before.status.clone()),
            to_status: Set(to_status.to_owned()),
            created_at: Set(Utc::now()),
        };
        DailyRepository::insert_review(&txn, review)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let did_str = id.to_string();
        let audit_action = format!("DAILY_{action_str}");
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: &audit_action,
                resource_type: "business_daily",
                resource_id: Some(&did_str),
                request_id: rid.as_deref(),
                before_data: Some(json!({ "status": before.status, "version": before.version })),
                after_data: Some(json!({ "status": to_status, "comment": comment })),
            },
        )
        .await;

        txn.commit().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        Self::get_daily(db, id, rid).await
    }

    pub async fn request_correction(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        reason: &str,
        input: &DailyRawInput,
        rid: Option<String>,
    ) -> Result<CorrectionResponse, AppError> {
        let reason = reason.trim();
        if reason.is_empty() {
            return Err(AppError::BadRequest {
                code: "REASON_REQUIRED".to_owned(),
                message: "更正申请必须填写原因".to_owned(),
                request_id: rid,
            });
        }
        validate_raw_input(input).map_err(|e| e.to_app_error(rid.clone()))?;

        let before = Self::get_daily(db, id, rid.clone()).await?;
        ensure_can_request_adjustment(parse_daily_status(&before.status))
            .map_err(|e| e.to_app_error(rid.clone()))?;

        let adj_id = Uuid::new_v4();
        let now = Utc::now();
        let active = report_adjustments::ActiveModel {
            id: Set(adj_id),
            daily_id: Set(id),
            requested_by: Set(Some(actor_id)),
            approved_by: Set(None),
            reason: Set(reason.to_owned()),
            before_data: Set(serde_json::to_value(&before.input).unwrap_or_else(|_| json!({}))),
            after_data: Set(serde_json::to_value(input).unwrap_or_else(|_| json!({}))),
            status: Set("PENDING".to_owned()),
            created_at: Set(now),
            approved_at: Set(None),
        };

        let created = DailyRepository::insert_adjustment(db, active)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let adj_str = adj_id.to_string();
        AuditService::record(
            db,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "DAILY_CORRECTION_REQUEST",
                resource_type: "report_adjustment",
                resource_id: Some(&adj_str),
                request_id: rid.as_deref(),
                before_data: Some(json!({ "dailyId": id })),
                after_data: Some(json!({ "reason": reason })),
            },
        )
        .await;

        Ok(CorrectionResponse {
            id: created.id,
            daily_id: id,
            status: created.status,
            reason: created.reason,
            created_at: created.created_at,
        })
    }

    async fn hydrate_adjustments(
        db: &DatabaseConnection,
        rows: Vec<report_adjustments::Model>,
        rid: Option<String>,
    ) -> Result<Vec<AdjustmentItemDto>, AppError> {
        if rows.is_empty() {
            return Ok(vec![]);
        }
        let daily_ids: Vec<Uuid> = rows.iter().map(|r| r.daily_id).collect();
        let date_map = DailyRepository::load_business_dates(db, daily_ids)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let mut user_ids: Vec<Uuid> = Vec::new();
        for r in &rows {
            if let Some(u) = r.requested_by {
                user_ids.push(u);
            }
            if let Some(u) = r.approved_by {
                user_ids.push(u);
            }
        }
        let name_map = DailyRepository::load_display_names(db, user_ids)
            .await
            .unwrap_or_default();

        Ok(rows
            .into_iter()
            .map(|r| AdjustmentItemDto {
                id: r.id,
                daily_id: r.daily_id,
                business_date: date_map
                    .get(&r.daily_id)
                    .map(|d| d.format("%Y-%m-%d").to_string()),
                requested_by: r.requested_by,
                requested_by_name: r.requested_by.and_then(|u| name_map.get(&u).cloned()),
                approved_by: r.approved_by,
                approved_by_name: r.approved_by.and_then(|u| name_map.get(&u).cloned()),
                reason: r.reason,
                before_data: r.before_data,
                after_data: r.after_data,
                status: r.status,
                created_at: r.created_at,
                approved_at: r.approved_at,
            })
            .collect())
    }

    pub async fn list_adjustments(
        db: &DatabaseConnection,
        status: Option<&str>,
        rid: Option<String>,
    ) -> Result<AdjustmentListResponse, AppError> {
        let rows = DailyRepository::list_adjustments(db, status)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let items = Self::hydrate_adjustments(db, rows, rid).await?;
        Ok(AdjustmentListResponse { items })
    }

    pub async fn approve_adjustment(
        db: &DatabaseConnection,
        actor_id: Uuid,
        adjustment_id: Uuid,
        rid: Option<String>,
    ) -> Result<AdjustmentItemDto, AppError> {
        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let adj = match DailyRepository::find_adjustment_by_id(&txn, adjustment_id).await {
            Ok(Some(row)) => row,
            Ok(None) => {
                let _ = txn.rollback().await;
                return Err(AppError::NotFound {
                    message: "更正申请不存在".to_owned(),
                    request_id: rid,
                });
            }
            Err(_) => {
                let _ = txn.rollback().await;
                return Err(AppError::Internal { request_id: rid });
            }
        };

        if let Err(err) =
            ensure_can_decide_adjustment(&adj.status, adj.requested_by, actor_id, rid.clone())
        {
            let _ = txn.rollback().await;
            return Err(err);
        }

        let after_input = match parse_adjustment_after_data(&adj.after_data, rid.clone()) {
            Ok(input) => input,
            Err(err) => {
                let _ = txn.rollback().await;
                return Err(err);
            }
        };
        if let Err(err) = validate_raw_input(&after_input) {
            let _ = txn.rollback().await;
            return Err(err.to_app_error(rid));
        }

        let daily = match DailyRepository::find_by_id(&txn, adj.daily_id).await {
            Ok(Some(row)) => row,
            Ok(None) => {
                let _ = txn.rollback().await;
                return Err(AppError::NotFound {
                    message: "关联营业日报不存在".to_owned(),
                    request_id: rid,
                });
            }
            Err(_) => {
                let _ = txn.rollback().await;
                return Err(AppError::Internal { request_id: rid });
            }
        };

        if let Err(err) = ensure_can_request_adjustment(parse_daily_status(&daily.status)) {
            let _ = txn.rollback().await;
            return Err(err.to_app_error(rid));
        }

        let current_metrics = match DailyRepository::find_metrics(&txn, adj.daily_id).await {
            Ok(m) => metrics_to_input(m),
            Err(_) => {
                let _ = txn.rollback().await;
                return Err(AppError::Internal { request_id: rid });
            }
        };

        let adj_affected = match DailyRepository::update_adjustment_status_if_pending(
            &txn,
            adjustment_id,
            "APPROVED",
            actor_id,
        )
        .await
        {
            Ok(n) => n,
            Err(_) => {
                let _ = txn.rollback().await;
                return Err(AppError::Internal { request_id: rid });
            }
        };
        if adj_affected == 0 {
            let _ = txn.rollback().await;
            return Err(AppError::Conflict {
                code: "ADJUSTMENT_STATUS_CONFLICT".to_owned(),
                message: "更正申请状态已变更，请刷新后重试".to_owned(),
                request_id: rid,
            });
        }

        if DailyRepository::upsert_metrics(&txn, adj.daily_id, &after_input)
            .await
            .is_err()
        {
            let _ = txn.rollback().await;
            return Err(AppError::Internal { request_id: rid });
        }

        let daily_affected =
            match DailyRepository::bump_approved_version_with_lock(&txn, daily.id, daily.version)
                .await
            {
                Ok(n) => n,
                Err(_) => {
                    let _ = txn.rollback().await;
                    return Err(AppError::Internal { request_id: rid });
                }
            };
        if daily_affected == 0 {
            let _ = txn.rollback().await;
            return Err(AppError::Conflict {
                code: "VERSION_CONFLICT".to_owned(),
                message: "日报状态或版本已变更，请刷新后重试".to_owned(),
                request_id: rid,
            });
        }

        let adj_str = adjustment_id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "DAILY_CORRECTION_APPROVE",
                resource_type: "report_adjustment",
                resource_id: Some(&adj_str),
                request_id: rid.as_deref(),
                before_data: Some(json!({
                    "dailyId": daily.id,
                    "businessDate": daily.business_date.format("%Y-%m-%d").to_string(),
                    "version": daily.version,
                    "status": adj.status,
                    "reason": adj.reason,
                    "requestedBeforeData": adj.before_data,
                    "appliedBeforeData": current_metrics,
                })),
                after_data: Some(json!({
                    "dailyId": daily.id,
                    "businessDate": daily.business_date.format("%Y-%m-%d").to_string(),
                    "version": daily.version + 1,
                    "status": "APPROVED",
                    "afterData": after_input,
                })),
            },
        )
        .await;

        txn.commit().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let updated = DailyRepository::find_adjustment_by_id(db, adjustment_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "更正申请不存在".to_owned(),
                request_id: rid.clone(),
            })?;
        Self::hydrate_adjustments(db, vec![updated], rid.clone())
            .await?
            .into_iter()
            .next()
            .ok_or(AppError::Internal { request_id: rid })
    }

    pub async fn reject_adjustment(
        db: &DatabaseConnection,
        actor_id: Uuid,
        adjustment_id: Uuid,
        reason: &str,
        rid: Option<String>,
    ) -> Result<AdjustmentItemDto, AppError> {
        let reject_reason = reason.trim();
        if reject_reason.is_empty() {
            return Err(AppError::BadRequest {
                code: "REASON_REQUIRED".to_owned(),
                message: "驳回更正申请必须填写原因".to_owned(),
                request_id: rid,
            });
        }

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let adj = match DailyRepository::find_adjustment_by_id(&txn, adjustment_id).await {
            Ok(Some(row)) => row,
            Ok(None) => {
                let _ = txn.rollback().await;
                return Err(AppError::NotFound {
                    message: "更正申请不存在".to_owned(),
                    request_id: rid,
                });
            }
            Err(_) => {
                let _ = txn.rollback().await;
                return Err(AppError::Internal { request_id: rid });
            }
        };

        if let Err(err) =
            ensure_can_decide_adjustment(&adj.status, adj.requested_by, actor_id, rid.clone())
        {
            let _ = txn.rollback().await;
            return Err(err);
        }

        let adj_affected = match DailyRepository::update_adjustment_status_if_pending(
            &txn,
            adjustment_id,
            "REJECTED",
            actor_id,
        )
        .await
        {
            Ok(n) => n,
            Err(_) => {
                let _ = txn.rollback().await;
                return Err(AppError::Internal { request_id: rid });
            }
        };
        if adj_affected == 0 {
            let _ = txn.rollback().await;
            return Err(AppError::Conflict {
                code: "ADJUSTMENT_STATUS_CONFLICT".to_owned(),
                message: "更正申请状态已变更，请刷新后重试".to_owned(),
                request_id: rid,
            });
        }

        let adj_str = adjustment_id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "DAILY_CORRECTION_REJECT",
                resource_type: "report_adjustment",
                resource_id: Some(&adj_str),
                request_id: rid.as_deref(),
                before_data: Some(json!({
                    "dailyId": adj.daily_id,
                    "status": adj.status,
                    "reason": adj.reason,
                })),
                after_data: Some(json!({
                    "dailyId": adj.daily_id,
                    "status": "REJECTED",
                    "rejectReason": reject_reason,
                })),
            },
        )
        .await;

        txn.commit().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let updated = DailyRepository::find_adjustment_by_id(db, adjustment_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "更正申请不存在".to_owned(),
                request_id: rid.clone(),
            })?;
        Self::hydrate_adjustments(db, vec![updated], rid.clone())
            .await?
            .into_iter()
            .next()
            .ok_or(AppError::Internal { request_id: rid })
    }
}

pub struct ReportService;

fn r2(v: Decimal) -> Decimal {
    v.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

fn r4(v: Decimal) -> Decimal {
    v.round_dp_with_strategy(4, RoundingStrategy::MidpointAwayFromZero)
}

fn safe_div(num: Decimal, den: Decimal, scale: u32) -> Decimal {
    if den.is_zero() {
        return Decimal::ZERO.round_dp(scale);
    }
    (num / den).round_dp_with_strategy(scale, RoundingStrategy::MidpointAwayFromZero)
}

fn compute_totals(items: &[DailyRecordDto], seat_count: i32, daily_open_hours: i32) -> MonthlyTotalsDto {
    let mut t = MonthlyTotalsDto::default();
    let mut elec_days: i64 = 0;
    for item in items {
        t.net_fee_third_party += item.input.net_fee_third_party;
        t.net_fee_cash += item.input.net_fee_cash;
        t.net_fee_offline += item.calculated.net_fee_offline;
        t.meituan_amount += item.input.meituan_amount;
        t.douyin_amount += item.input.douyin_amount;
        t.online_group_total += item.calculated.online_group_total;
        t.net_fee_total += item.calculated.net_fee_total;
        t.noodle_sausage_tissue += item.input.noodle_sausage_tissue;
        t.snacks += item.input.snacks;
        t.fridge_drinks += item.input.fridge_drinks;
        t.homemade_goods += item.input.homemade_goods;
        t.fried_rice_bowls += item.input.fried_rice_bowls;
        t.ice_cream += item.input.ice_cream;
        t.errand_cigarette_betelnut += item.input.errand_cigarette_betelnut;
        t.water_bar_tea += item.input.water_bar_tea;
        t.goods_prize += item.input.goods_prize;
        t.goods_voucher_deduction += item.input.goods_voucher_deduction;
        t.custom_peripherals += item.input.custom_peripherals;
        t.normal_goods_total += item.calculated.normal_goods_total;
        t.goods_total += item.calculated.goods_total;
        t.total_revenue += item.calculated.total_revenue;
        t.voucher_gift_amount += item.input.voucher_gift_amount;
        t.third_party_total += item.input.third_party_total;
        t.cash_should_deposit += item.calculated.cash_should_deposit;
        t.boss_reward += item.input.boss_reward;
        t.recharge_gift += item.input.recharge_gift;
        t.net_fee_grand_total += item.calculated.net_fee_grand_total;
        t.net_fee_consumption += item.input.net_fee_consumption;
        t.online_count += i64::from(item.input.online_count);
        t.online_duration += item.input.online_duration;
        t.drink_cups += i64::from(item.input.drink_cups);
        t.new_members += i64::from(item.input.new_members);
        if let Some(elec) = item.input.electricity_usage {
            t.electricity_usage += elec;
            elec_days += 1;
        }
    }

    t.net_fee_third_party = r2(t.net_fee_third_party);
    t.net_fee_cash = r2(t.net_fee_cash);
    t.net_fee_offline = r2(t.net_fee_offline);
    t.meituan_amount = r2(t.meituan_amount);
    t.douyin_amount = r2(t.douyin_amount);
    t.online_group_total = r2(t.online_group_total);
    t.net_fee_total = r2(t.net_fee_total);
    t.noodle_sausage_tissue = r2(t.noodle_sausage_tissue);
    t.snacks = r2(t.snacks);
    t.fridge_drinks = r2(t.fridge_drinks);
    t.homemade_goods = r2(t.homemade_goods);
    t.fried_rice_bowls = r2(t.fried_rice_bowls);
    t.ice_cream = r2(t.ice_cream);
    t.errand_cigarette_betelnut = r2(t.errand_cigarette_betelnut);
    t.water_bar_tea = r2(t.water_bar_tea);
    t.goods_prize = r2(t.goods_prize);
    t.goods_voucher_deduction = r2(t.goods_voucher_deduction);
    t.custom_peripherals = r2(t.custom_peripherals);
    t.normal_goods_total = r2(t.normal_goods_total);
    t.goods_total = r2(t.goods_total);
    t.total_revenue = r2(t.total_revenue);
    t.voucher_gift_amount = r2(t.voucher_gift_amount);
    t.third_party_total = r2(t.third_party_total);
    t.cash_should_deposit = r2(t.cash_should_deposit);
    t.boss_reward = r2(t.boss_reward);
    t.recharge_gift = r2(t.recharge_gift);
    t.net_fee_grand_total = r2(t.net_fee_grand_total);
    t.net_fee_consumption = r2(t.net_fee_consumption);
    t.online_duration = r2(t.online_duration);
    t.electricity_usage = r2(t.electricity_usage);

    let online_dec = Decimal::from(t.online_count);
    let cups_dec = Decimal::from(t.drink_cups);
    let days_dec = Decimal::from(items.len() as i64);
    let seat_dec = Decimal::from(seat_count.max(0));
    let open_hours_dec = Decimal::from(daily_open_hours.clamp(1, 24));

    t.order_rate = r4(safe_div(cups_dec, online_dec, 4));
    t.avg_duration = r2(safe_div(t.online_duration, online_dec, 2));
    t.avg_spend_per_person = r2(safe_div(t.total_revenue, online_dec, 2));
    t.avg_occupancy_rate = r4(safe_div(
        t.online_duration,
        seat_dec * open_hours_dec * days_dec,
        4,
    ));
    t.avg_revenue_per_seat = r2(safe_div(t.total_revenue, seat_dec * days_dec, 2));
    t.electricity_per_seat_day = r2(safe_div(
        t.electricity_usage,
        seat_dec * Decimal::from(elec_days),
        2,
    ));
    t.electricity_per_seat_hour = r4(safe_div(t.electricity_usage, t.online_duration, 4));
    t
}

impl ReportService {
    #[allow(clippy::type_complexity)]
    async fn load_month_buckets(
        db: &DatabaseConnection,
        month: &str,
        store_id: Option<Uuid>,
        rid: Option<String>,
    ) -> Result<
        (
            Option<Uuid>,
            String,
            i32,
            i32,
            Vec<DailyRecordDto>,
            Vec<DailyRecordDto>,
            usize,
        ),
        AppError,
    > {
        let (start, end) = month_bounds(month).ok_or_else(|| AppError::BadRequest {
            code: "INVALID_MONTH".to_owned(),
            message: "月份格式须为 YYYY-MM".to_owned(),
            request_id: rid.clone(),
        })?;
        let store = match store_id {
            Some(sid) => StoreRepository::find_by_id(db, sid)
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?,
            None => StoreRepository::find_first(db)
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?,
        };
        let resolved_store_id = store.as_ref().map(|s| s.id);
        let store_name = store
            .as_ref()
            .map_or_else(String::new, |s| s.store_name.clone());
        let seat_count = store.as_ref().map_or(0, |s| s.seat_count);
        let daily_open_hours = store.as_ref().map_or(24, |s| i32::from(s.daily_open_hours));

        let rows = DailyRepository::list_by_month(db, start, end, resolved_store_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let mut approved = Vec::new();
        let mut pending = Vec::new();
        let mut draft_or_rejected: usize = 0;

        for row in rows {
            let dto = BusinessService::hydrate_daily(db, row, rid.clone()).await?;
            let st = parse_daily_status(&dto.status);
            let record_status = match st {
                DailyStatus::Draft => DailyRecordStatus::Draft,
                DailyStatus::PendingReview => DailyRecordStatus::PendingReview,
                DailyStatus::Rejected => DailyRecordStatus::Rejected,
                DailyStatus::Approved => DailyRecordStatus::Approved,
                DailyStatus::Locked => DailyRecordStatus::Locked,
            };
            let eligible = is_eligible_for_formal_report(ReportInclusionInput {
                status: record_status,
                historical_verification: HistoricalVerificationStatus::NotHistorical,
            });
            if eligible {
                approved.push(dto);
            } else if st == DailyStatus::PendingReview {
                pending.push(dto);
            } else {
                draft_or_rejected += 1;
            }
        }

        Ok((
            resolved_store_id,
            store_name,
            seat_count,
            daily_open_hours,
            approved,
            pending,
            draft_or_rejected,
        ))
    }

    pub async fn get_monthly(
        db: &DatabaseConnection,
        month: &str,
        store_id: Option<Uuid>,
        rid: Option<String>,
    ) -> Result<MonthlyReportResponse, AppError> {
        let (_, store_name, seat_count, daily_open_hours, approved, pending, draft_or_rejected) =
            Self::load_month_buckets(db, month, store_id, rid).await?;
        let totals = compute_totals(&approved, seat_count, daily_open_hours);
        Ok(MonthlyReportResponse {
            month: month.to_owned(),
            store_name,
            seat_count,
            approved_days: approved.len(),
            pending_days: pending.len(),
            draft_or_rejected_days: draft_or_rejected,
            items: approved,
            totals,
        })
    }

    pub async fn get_overview(
        db: &DatabaseConnection,
        month: &str,
        store_id: Option<Uuid>,
        rid: Option<String>,
    ) -> Result<OverviewResponse, AppError> {
        let (resolved_store_id, store_name, seat_count, daily_open_hours, approved, pending, _) =
            Self::load_month_buckets(db, month, store_id, rid).await?;
        let totals = compute_totals(&approved, seat_count, daily_open_hours);
        let trends = approved
            .iter()
            .map(|d| TrendPointDto {
                business_date: d.business_date.clone(),
                total_revenue: d.calculated.total_revenue,
                net_fee_total: d.calculated.net_fee_total,
                goods_total: d.calculated.goods_total,
                occupancy_rate: d.calculated.occupancy_rate,
                online_count: d.input.online_count,
            })
            .collect();

        Ok(OverviewResponse {
            month: month.to_owned(),
            store_id: resolved_store_id,
            store_name,
            seat_count,
            approved_days: approved.len(),
            pending_days: pending.len(),
            total_revenue: totals.total_revenue,
            net_fee_total: totals.net_fee_total,
            goods_total: totals.goods_total,
            cash_should_deposit: totals.cash_should_deposit,
            net_fee_consumption: totals.net_fee_consumption,
            online_count: totals.online_count,
            online_duration: totals.online_duration,
            new_members: totals.new_members,
            electricity_usage: totals.electricity_usage,
            avg_electricity_per_seat_day: totals.electricity_per_seat_day,
            avg_order_rate: totals.order_rate,
            avg_duration: totals.avg_duration,
            avg_spend_per_person: totals.avg_spend_per_person,
            avg_occupancy_rate: totals.avg_occupancy_rate,
            avg_revenue_per_seat: totals.avg_revenue_per_seat,
            trends,
            pending_reviews: pending,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn adjustment_decision_guards_self_review_and_status() {
        let requester = Uuid::new_v4();
        let reviewer = Uuid::new_v4();

        assert!(ensure_can_decide_adjustment("PENDING", Some(requester), reviewer, None).is_ok());

        let self_err = ensure_can_decide_adjustment("PENDING", Some(requester), requester, None)
            .expect_err("self-review must be forbidden");
        assert_eq!(self_err.status_code().as_u16(), 403);

        for st in ["APPROVED", "REJECTED", "CANCELLED"] {
            let conflict = ensure_can_decide_adjustment(st, Some(requester), reviewer, None)
                .expect_err("non-pending adjustment must conflict");
            assert_eq!(conflict.status_code().as_u16(), 409);
        }
    }

    #[test]
    fn parse_adjustment_after_data_validates_daily_raw_input() {
        let input = DailyRawInput {
            net_fee_third_party: Decimal::from_str("100.00").unwrap(),
            net_fee_cash: Decimal::from_str("-10.00").unwrap(),
            meituan_amount: Decimal::ZERO,
            douyin_amount: Decimal::ZERO,
            noodle_sausage_tissue: Decimal::ZERO,
            snacks: Decimal::ZERO,
            fridge_drinks: Decimal::ZERO,
            homemade_goods: Decimal::ZERO,
            fried_rice_bowls: Decimal::ZERO,
            ice_cream: Decimal::ZERO,
            errand_cigarette_betelnut: Decimal::ZERO,
            water_bar_tea: Decimal::ZERO,
            goods_prize: Decimal::ZERO,
            goods_voucher_deduction: Decimal::ZERO,
            custom_peripherals: Decimal::ZERO,
            voucher_gift_amount: Decimal::ZERO,
            third_party_total: Decimal::ZERO,
            boss_reward: Decimal::ZERO,
            recharge_gift: Decimal::ZERO,
            net_fee_consumption: Decimal::ZERO,
            online_count: 10,
            online_duration: Decimal::from_str("20.5").unwrap(),
            drink_cups: 1,
            new_members: 2,
            electricity_usage: None,
        };
        let encoded = serde_json::to_value(&input).expect("serialize");
        let parsed = parse_adjustment_after_data(&encoded, None).expect("deserialize");
        assert_eq!(parsed, input);

        let bad = json!({ "netFeeCash": "not-a-number" });
        let err = parse_adjustment_after_data(&bad, None).expect_err("bad payload must fail");
        assert_eq!(err.status_code().as_u16(), 400);
    }
}
