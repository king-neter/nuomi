//! 审计日志查询路由（`GET /audit-logs`），按时间倒序多条件分页返回操作审计与接口调用记录。

use axum::Json;
use axum::extract::{Query, State};
use nbs_audit::application::{AuditListResponse, AuditService};
use nbs_audit::infrastructure::AuditListFilter;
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
    pub client_type: Option<String>,
    pub actor_username: Option<String>,
    pub http_method: Option<String>,
    pub request_path: Option<String>,
    pub response_status: Option<i32>,
}

pub async fn list_audit_logs(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<AuditListQuery>,
) -> Result<Json<AuditListResponse>, AppError> {
    auth_user.require_any_permission(&["system:role:list", "system:user:list"])?;
    let db = state.require_db(auth_user.request_id.clone())?;
    let filter = AuditListFilter {
        action: query.action,
        client_type: query.client_type,
        actor_username: query.actor_username,
        http_method: query.http_method,
        request_path: query.request_path,
        response_status: query.response_status,
    };
    Ok(Json(
        AuditService::list_page(
            db,
            &filter,
            query.page.unwrap_or(1),
            query.page_size.unwrap_or(20),
            auth_user.request_id,
        )
        .await?,
    ))
}
