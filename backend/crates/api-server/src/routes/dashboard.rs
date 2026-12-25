//! 管理后台首页系统总览路由（`GET /dashboard/summary`）。
//! 汇总门店/用户/角色/菜单统计、近期审计日志与基础设施健康状态。

use audit::application::{AuditLogDto, AuditService};
use audit::infrastructure::AuditRepository;
use axum::Json;
use axum::extract::State;
use business::infrastructure::StoreRepository;
use common::AppError;
use menu::infrastructure::MenuRepository;
use rbac::infrastructure::RbacRepository;
use redis::AsyncCommands;
use serde::Serialize;
use user::infrastructure::UserRepository;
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub database_status: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub redis_status: Option<&'static str>,
    pub stores: Vec<StoreBrief>,
    pub recent_audits: Vec<AuditLogDto>,
}

pub async fn get_dashboard_summary(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> Result<Json<DashboardSummaryResponse>, AppError> {
    let db = state.require_db(auth_user.request_id.clone())?;
    let is_super_admin = auth_user.is_super_admin();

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

    let (database_status, redis_status) = if is_super_admin {
        let redis = match state.redis() {
            None => "disabled",
            Some(mut conn) => match conn.get::<_, Option<String>>("__health_ping__").await {
                Ok(_) => "ok",
                Err(_) => "error",
            },
        };
        (Some("ok"), Some(redis))
    } else {
        (None, None)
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
        database_status,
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
