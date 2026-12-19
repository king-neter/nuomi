use axum::Json;
use axum::extract::{Query, State};
use nbs_business::domain::{
    DailyRecordStatus, HistoricalVerificationStatus, ReportInclusionInput,
    is_eligible_for_formal_report,
};
use nbs_common::AppError;
use nbs_workflow::domain::DailyStatus;
use rust_decimal::{Decimal, RoundingStrategy};
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement, Value};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::routes::business::{
    DailyRecordDto, load_daily_record, month_bounds, parse_daily_status,
};
use crate::security::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct MonthQuery {
    pub month: Option<String>,
}

#[derive(Debug, Serialize, Default)]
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
    pub normal_goods_total: Decimal,
    pub errand_cigarette_betelnut: Decimal,
    pub rice_noodles: Decimal,
    pub tea_water: Decimal,
    pub prize_parking_voucher: Decimal,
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
    pub order_rate: Decimal,
    pub avg_duration: Decimal,
    pub avg_spend_per_person: Decimal,
    pub avg_occupancy_rate: Decimal,
    pub avg_revenue_per_seat: Decimal,
}

#[derive(Debug, Serialize)]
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendPointDto {
    pub business_date: String,
    pub total_revenue: Decimal,
    pub net_fee_total: Decimal,
    pub goods_total: Decimal,
    pub occupancy_rate: Decimal,
    pub online_count: i32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewResponse {
    pub month: String,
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
    pub avg_order_rate: Decimal,
    pub avg_duration: Decimal,
    pub avg_spend_per_person: Decimal,
    pub avg_occupancy_rate: Decimal,
    pub avg_revenue_per_seat: Decimal,
    pub trends: Vec<TrendPointDto>,
    pub pending_reviews: Vec<DailyRecordDto>,
}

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

fn compute_totals(items: &[DailyRecordDto], seat_count: i32) -> MonthlyTotalsDto {
    let mut t = MonthlyTotalsDto::default();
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
        t.normal_goods_total += item.calculated.normal_goods_total;
        t.errand_cigarette_betelnut += item.input.errand_cigarette_betelnut;
        t.rice_noodles += item.input.rice_noodles;
        t.tea_water += item.input.tea_water;
        t.prize_parking_voucher += item.input.prize_parking_voucher;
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
    t.normal_goods_total = r2(t.normal_goods_total);
    t.errand_cigarette_betelnut = r2(t.errand_cigarette_betelnut);
    t.rice_noodles = r2(t.rice_noodles);
    t.tea_water = r2(t.tea_water);
    t.prize_parking_voucher = r2(t.prize_parking_voucher);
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

    let online_dec = Decimal::from(t.online_count);
    let cups_dec = Decimal::from(t.drink_cups);
    let days_dec = Decimal::from(items.len() as i64);
    let seat_dec = Decimal::from(seat_count.max(0));

    t.order_rate = r4(safe_div(cups_dec, online_dec, 4));
    t.avg_duration = r2(safe_div(t.online_duration, online_dec, 2));
    t.avg_spend_per_person = r2(safe_div(t.total_revenue, online_dec, 2));
    t.avg_occupancy_rate = r4(safe_div(
        t.online_duration,
        seat_dec * Decimal::from(24) * days_dec,
        4,
    ));
    t.avg_revenue_per_seat = r2(safe_div(t.total_revenue, seat_dec * days_dec, 2));
    t
}

async fn load_month_records(
    db: &sea_orm::DatabaseConnection,
    month: &str,
    rid: Option<String>,
) -> Result<(String, i32, Vec<DailyRecordDto>, Vec<DailyRecordDto>, usize), AppError> {
    let (start, end) = month_bounds(month).ok_or_else(|| AppError::BadRequest {
        code: "INVALID_MONTH".to_owned(),
        message: "月份格式须为 YYYY-MM".to_owned(),
        request_id: rid.clone(),
    })?;

    let store_row = db
        .query_one(Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT store_name, seat_count FROM stores ORDER BY created_at ASC LIMIT 1".to_owned(),
        ))
        .await
        .ok()
        .flatten();
    let store_name = store_row
        .as_ref()
        .and_then(|r| r.try_get::<String>("", "store_name").ok())
        .unwrap_or_else(|| "糯米电竞（乐活街店）".to_owned());
    let seat_count = store_row
        .as_ref()
        .and_then(|r| r.try_get::<i32>("", "seat_count").ok())
        .unwrap_or(75);

    let rows = db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT id FROM business_daily WHERE business_date >= $1 AND business_date < $2 \
             ORDER BY business_date ASC",
            vec![
                Value::ChronoDate(Some(Box::new(start))),
                Value::ChronoDate(Some(Box::new(end))),
            ],
        ))
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

    let mut approved = Vec::new();
    let mut pending = Vec::new();
    let mut draft_or_rejected: usize = 0;

    for row in rows {
        if let Ok(id) = row.try_get::<Uuid>("", "id")
            && let Ok(dto) = load_daily_record(db, id, rid.clone()).await
        {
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
    }

    Ok((store_name, seat_count, approved, pending, draft_or_rejected))
}

pub async fn get_monthly_report(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<MonthQuery>,
) -> Result<Json<MonthlyReportResponse>, AppError> {
    auth_user.require_any_permission(&[
        "business:report:monthly",
        "business:report:daily",
        "business:daily:list",
    ])?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or(AppError::Internal {
        request_id: rid.clone(),
    })?;
    let month = query.month.unwrap_or_else(|| "2026-02".to_owned());

    let (store_name, seat_count, approved, pending, draft_or_rejected) =
        load_month_records(db, &month, rid).await?;
    let totals = compute_totals(&approved, seat_count);

    Ok(Json(MonthlyReportResponse {
        month,
        store_name,
        seat_count,
        approved_days: approved.len(),
        pending_days: pending.len(),
        draft_or_rejected_days: draft_or_rejected,
        items: approved,
        totals,
    }))
}

pub async fn get_overview_report(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<MonthQuery>,
) -> Result<Json<OverviewResponse>, AppError> {
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or(AppError::Internal {
        request_id: rid.clone(),
    })?;
    let month = query.month.unwrap_or_else(|| "2026-02".to_owned());

    let (store_name, seat_count, approved, pending, _) =
        load_month_records(db, &month, rid).await?;
    let totals = compute_totals(&approved, seat_count);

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

    Ok(Json(OverviewResponse {
        month,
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
        avg_order_rate: totals.order_rate,
        avg_duration: totals.avg_duration,
        avg_spend_per_person: totals.avg_spend_per_person,
        avg_occupancy_rate: totals.avg_occupancy_rate,
        avg_revenue_per_seat: totals.avg_revenue_per_seat,
        trends,
        pending_reviews: pending,
    }))
}
