use axum::Json;
use axum::extract::State;
use nbs_common::AppError;
use redis::AsyncCommands;
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement};
use serde::Serialize;
use uuid::Uuid;

use crate::routes::audits::AuditLogDto;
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

async fn count_query(db: &sea_orm::DatabaseConnection, sql: &str) -> i64 {
    db.query_one(Statement::from_string(
        DatabaseBackend::Postgres,
        sql.to_owned(),
    ))
    .await
    .ok()
    .flatten()
    .and_then(|r| r.try_get::<i64>("", "cnt").ok())
    .unwrap_or(0)
}

pub async fn get_dashboard_summary(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> Result<Json<DashboardSummaryResponse>, AppError> {
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: auth_user.request_id.clone(),
    })?;

    let store_count = count_query(db, "SELECT COUNT(*)::BIGINT AS cnt FROM stores").await;
    let total_user_count = count_query(db, "SELECT COUNT(*)::BIGINT AS cnt FROM users").await;
    let active_user_count = count_query(
        db,
        "SELECT COUNT(*)::BIGINT AS cnt FROM users WHERE status = 'ACTIVE'",
    )
    .await;
    let role_count = count_query(db, "SELECT COUNT(*)::BIGINT AS cnt FROM roles").await;
    let permission_count = count_query(db, "SELECT COUNT(*)::BIGINT AS cnt FROM permissions").await;
    let admin_menu_count = count_query(
        db,
        "SELECT COUNT(*)::BIGINT AS cnt FROM menus WHERE platform = 'ADMIN'",
    )
    .await;
    let miniapp_menu_count = count_query(
        db,
        "SELECT COUNT(*)::BIGINT AS cnt FROM menus WHERE platform = 'MINIAPP'",
    )
    .await;
    let recent_audit_count =
        count_query(db, "SELECT COUNT(*)::BIGINT AS cnt FROM audit_logs").await;

    let store_rows = db
        .query_all(Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT id, store_code, store_name, status FROM stores ORDER BY store_code".to_owned(),
        ))
        .await
        .unwrap_or_default();

    let stores = store_rows
        .into_iter()
        .filter_map(|r| {
            Some(StoreBrief {
                id: r.try_get("", "id").ok()?,
                store_code: r.try_get("", "store_code").ok()?,
                store_name: r.try_get("", "store_name").ok()?,
                status: r.try_get("", "status").unwrap_or(1),
            })
        })
        .collect();

    let can_view_audits = auth_user.has_permission("system:role:list")
        || auth_user.has_permission("system:user:list");

    let recent_audits = if can_view_audits {
        let rows = db
            .query_all(Statement::from_string(
                DatabaseBackend::Postgres,
                "SELECT a.id, a.actor_user_id, u.username AS actor_username, a.action, \
                 a.resource_type, a.resource_id, a.request_id, a.before_data, a.after_data, a.created_at \
                 FROM audit_logs a LEFT JOIN users u ON u.id = a.actor_user_id \
                 ORDER BY a.created_at DESC LIMIT 8"
                    .to_owned(),
            ))
            .await
            .unwrap_or_default();

        rows.into_iter()
            .filter_map(|r| {
                Some(AuditLogDto {
                    id: r.try_get("", "id").ok()?,
                    actor_user_id: r.try_get("", "actor_user_id").ok().flatten(),
                    actor_username: r.try_get("", "actor_username").ok().flatten(),
                    action: r.try_get("", "action").unwrap_or_default(),
                    resource_type: r.try_get("", "resource_type").unwrap_or_default(),
                    resource_id: r.try_get("", "resource_id").ok().flatten(),
                    request_id: r.try_get("", "request_id").ok().flatten(),
                    before_data: r.try_get("", "before_data").ok().flatten(),
                    after_data: r.try_get("", "after_data").ok().flatten(),
                    created_at: r.try_get("", "created_at").ok()?,
                })
            })
            .collect()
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
        stores,
        recent_audits,
    }))
}
