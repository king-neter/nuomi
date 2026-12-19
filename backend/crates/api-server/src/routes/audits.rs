use axum::Json;
use axum::extract::{Query, State};
use chrono::{DateTime, Utc};
use nbs_common::AppError;
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement, Value};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use uuid::Uuid;

use crate::security::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditListQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub action: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogDto {
    pub id: Uuid,
    pub actor_user_id: Option<Uuid>,
    pub actor_username: Option<String>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub request_id: Option<String>,
    pub before_data: Option<JsonValue>,
    pub after_data: Option<JsonValue>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditListResponse {
    pub items: Vec<AuditLogDto>,
    pub total: i64,
    pub page: u64,
    pub page_size: u64,
}

pub async fn list_audit_logs(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<AuditListQuery>,
) -> Result<Json<AuditListResponse>, AppError> {
    auth_user.require_any_permission(&["system:role:list", "system:user:list"])?;
    let rid = auth_user.request_id.clone();
    let db = state.db().ok_or_else(|| AppError::Internal {
        request_id: rid.clone(),
    })?;

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let offset = ((page - 1) * page_size) as i64;
    let action_filter = query
        .action
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let (total, rows) = if let Some(action) = action_filter {
        let pattern = format!("%{action}%");
        let cnt = db
            .query_one(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "SELECT COUNT(*)::BIGINT AS cnt FROM audit_logs WHERE action ILIKE $1",
                vec![Value::String(Some(Box::new(pattern.clone())))],
            ))
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .and_then(|r| r.try_get::<i64>("", "cnt").ok())
            .unwrap_or(0);
        let list = db
            .query_all(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "SELECT a.id, a.actor_user_id, u.username AS actor_username, a.action, \
                 a.resource_type, a.resource_id, a.request_id, a.before_data, a.after_data, a.created_at \
                 FROM audit_logs a LEFT JOIN users u ON u.id = a.actor_user_id \
                 WHERE a.action ILIKE $1 ORDER BY a.created_at DESC LIMIT $2 OFFSET $3",
                vec![
                    Value::String(Some(Box::new(pattern))),
                    Value::BigInt(Some(page_size as i64)),
                    Value::BigInt(Some(offset)),
                ],
            ))
            .await
            .map_err(|_| AppError::Internal { request_id: rid.clone() })?;
        (cnt, list)
    } else {
        let cnt = db
            .query_one(Statement::from_string(
                DatabaseBackend::Postgres,
                "SELECT COUNT(*)::BIGINT AS cnt FROM audit_logs".to_owned(),
            ))
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .and_then(|r| r.try_get::<i64>("", "cnt").ok())
            .unwrap_or(0);
        let list = db
            .query_all(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "SELECT a.id, a.actor_user_id, u.username AS actor_username, a.action, \
                 a.resource_type, a.resource_id, a.request_id, a.before_data, a.after_data, a.created_at \
                 FROM audit_logs a LEFT JOIN users u ON u.id = a.actor_user_id \
                 ORDER BY a.created_at DESC LIMIT $1 OFFSET $2",
                vec![
                    Value::BigInt(Some(page_size as i64)),
                    Value::BigInt(Some(offset)),
                ],
            ))
            .await
            .map_err(|_| AppError::Internal { request_id: rid.clone() })?;
        (cnt, list)
    };

    let items = rows
        .into_iter()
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
        .collect();

    Ok(Json(AuditListResponse {
        items,
        total,
        page,
        page_size,
    }))
}
