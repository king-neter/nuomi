//! 审计日志查询路由（`GET /audit-logs`），按时间倒序分页返回操作审计记录。

use axum::Json;
use axum::extract::{Query, State};
use nbs_audit::application::{AuditListResponse, AuditService};
use nbs_common::AppError;
use serde::Deserialize;

use crate::security::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditListQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub action: Option<String>,
}

pub async fn list_audit_logs(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<AuditListQuery>,
) -> Result<Json<AuditListResponse>, AppError> {
    auth_user.require_any_permission(&["system:role:list", "system:user:list"])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    Ok(Json(
        AuditService::list_page(
            db,
            query.action.as_deref(),
            query.page.unwrap_or(1),
            query.page_size.unwrap_or(20),
            auth_user.request_id,
        )
        .await?,
    ))
}
