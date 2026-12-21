//! 管理后台首页系统总览路由（`GET /dashboard/summary`）。
//! 汇总门店/用户/角色/菜单统计、近期审计日志与基础设施健康状态。

use axum::Json;
use axum::extract::State;
use nbs_audit::application::{AuditLogDto, AuditService};
use nbs_audit::infrastructure::AuditRepository;
use nbs_business::infrastructure::StoreRepository;
use nbs_common::AppError;
use nbs_menu::infrastructure::MenuRepository;
use nbs_rbac::infrastructure::RbacRepository;
use nbs_user::infrastructure::UserRepository;
use redis::AsyncCommands;
use serde::Serialize;
use uuid::Uuid;

use crate::security::AuthUser;
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreBrief {
    pub id: Uuid,
    pub store_code: String,
    pub store_name: String,
    pub status: i16,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummaryResponse {
    pub store_count: i64,
    pub active_user_count: i64,
    pub total_user_count: i64,
    pub role_count: i64,
    pub permission_count: i64,
    pub admin_menu_count: i64,
    pub miniapp_menu_count: i64,
    pub recent_audit_count: i64,
    pub database_status: &'static str,
    pub redis_status: &'static str,
    pub stores: Vec<StoreBrief>,
    pub recent_audits: Vec<AuditLogDto>,
}

pub async fn get_dashboard_summary(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> Result<Json<DashboardSummaryResponse>, AppError> {
    let db = state.require_db(auth_user.request_id.clone())?;

    let store_rows = StoreRepository::list_all(db).await.unwrap_or_default();
    let store_count = store_rows.len() as i64;
    let (total_user_count, active_user_count) = UserRepository::count_all_and_active(db)
        .await
        .unwrap_or((0, 0));
    let (role_count, permission_count) = RbacRepository::count_roles_and_permissions(db)
        .await
        .unwrap_or((0, 0));
    let admin_menu_count = MenuRepository::count_by_platform(db, "ADMIN")
        .await
        .unwrap_or(0);
    let miniapp_menu_count = MenuRepository::count_by_platform(db, "MINIAPP")
        .await
        .unwrap_or(0);
    let recent_audit_count = AuditRepository::count_all(db).await.unwrap_or(0);

    let can_view_audits = auth_user.has_permission("system:role:list")
        || auth_user.has_permission("system:user:list");
    let recent_audits = if can_view_audits {
        AuditService::list_recent(db, 8, auth_user.request_id)
            .await
            .unwrap_or_default()
    } else {
        vec![]
    };

    let redis_status = match state.redis() {
        None => "disabled",
        Some(mut conn) => match conn.get::<_, Option<String>>("__nbs_health_ping__").await {
            Ok(_) => "ok",
            Err(_) => "error",
        },
    };

    Ok(Json(DashboardSummaryResponse {
        store_count,
        active_user_count,
        total_user_count,
        role_count,
        permission_count,
        admin_menu_count,
        miniapp_menu_count,
        recent_audit_count,
        database_status: "ok",
        redis_status,
        stores: store_rows
            .into_iter()
            .map(|s| StoreBrief {
                id: s.id,
                store_code: s.store_code,
                store_name: s.store_name,
                status: s.status,
            })
            .collect(),
        recent_audits,
    }))
}
