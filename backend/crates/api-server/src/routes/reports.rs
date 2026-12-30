//! 经营报表统计路由（`/reports/monthly`、`/reports/overview`、`/reports/trends`）。
//! 仅汇总已审核通过（`APPROVED` / `LOCKED`）数据，全部金额由后端 Rust `Decimal` 计算。

use axum::Json;
use axum::extract::{Query, State};
use business::application::{
    MonthlyReportResponse, OverviewResponse, ReportService, TrendPointDto,
};
use chrono::Utc;
use common::AppError;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::security::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthQuery {
    pub month: Option<String>,
    pub store_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendsResponse {
    pub month: String,
    pub items: Vec<TrendPointDto>,
}

pub async fn get_monthly_report(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<MonthQuery>,
) -> Result<Json<MonthlyReportResponse>, AppError> {
    auth_user.require_any_permission(&["business:report:monthly", "business:report:daily"])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let month = query
        .month
        .unwrap_or_else(|| Utc::now().format("%Y-%m").to_string());
    Ok(Json(
        ReportService::get_monthly(db, &month, query.store_id, auth_user.request_id).await?,
    ))
}

pub async fn get_overview_report(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<MonthQuery>,
) -> Result<Json<OverviewResponse>, AppError> {
    auth_user.require_any_permission(&["business:report:monthly", "business:report:daily"])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let month = query
        .month
        .unwrap_or_else(|| Utc::now().format("%Y-%m").to_string());
    Ok(Json(
        ReportService::get_overview(db, &month, query.store_id, auth_user.request_id).await?,
    ))
}

pub async fn get_trends_report(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<MonthQuery>,
) -> Result<Json<TrendsResponse>, AppError> {
    auth_user.require_any_permission(&["business:report:monthly", "business:report:daily"])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let month = query
        .month
        .unwrap_or_else(|| Utc::now().format("%Y-%m").to_string());
    let overview =
        ReportService::get_overview(db, &month, query.store_id, auth_user.request_id).await?;
    Ok(Json(TrendsResponse {
        month,
        items: overview.trends,
    }))
}
