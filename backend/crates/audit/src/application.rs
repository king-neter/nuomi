//! nbs-audit Application Service（等价于 Java @Service）。

use chrono::{DateTime, Utc};
use nbs_common::AppError;
use sea_orm::{ConnectionTrait, DatabaseConnection};
use serde::Serialize;
use serde_json::Value as JsonValue;
use uuid::Uuid;

use crate::infrastructure::{AuditRepository, NewAuditLog};

#[derive(Debug, Clone, Serialize)]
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditListResponse {
    pub items: Vec<AuditLogDto>,
    pub total: i64,
    pub page: u64,
    pub page_size: u64,
}

pub struct AuditService;

impl AuditService {
    /// 记录审计日志；写入失败记录错误日志，不暴露内部细节。
    pub async fn record<C: ConnectionTrait>(conn: &C, entry: NewAuditLog<'_>) {
        let action = entry.action;
        let resource_type = entry.resource_type;
        if let Err(err) = AuditRepository::append(conn, entry).await {
            tracing::error!(error = %err, action, resource_type, "failed to append audit_logs");
        }
    }

    pub async fn list_page(
        db: &DatabaseConnection,
        action: Option<&str>,
        page: u64,
        page_size: u64,
        request_id: Option<String>,
    ) -> Result<AuditListResponse, AppError> {
        let page = page.max(1);
        let page_size = page_size.clamp(1, 100);
        let (rows, total) = AuditRepository::list_page(db, action, page, page_size)
            .await
            .map_err(|_| AppError::Internal {
                request_id: request_id.clone(),
            })?;
        let items = Self::hydrate_dtos(db, rows, request_id).await?;
        Ok(AuditListResponse {
            items,
            total,
            page,
            page_size,
        })
    }

    pub async fn list_recent(
        db: &DatabaseConnection,
        limit: u64,
        request_id: Option<String>,
    ) -> Result<Vec<AuditLogDto>, AppError> {
        let rows =
            AuditRepository::list_recent(db, limit)
                .await
                .map_err(|_| AppError::Internal {
                    request_id: request_id.clone(),
                })?;
        Self::hydrate_dtos(db, rows, request_id).await
    }

    async fn hydrate_dtos(
        db: &DatabaseConnection,
        rows: Vec<nbs_app_core::entities::audit_logs::Model>,
        request_id: Option<String>,
    ) -> Result<Vec<AuditLogDto>, AppError> {
        let actor_ids: Vec<Uuid> = rows.iter().filter_map(|r| r.actor_user_id).collect();
        let usernames = AuditRepository::load_usernames_map(db, actor_ids)
            .await
            .map_err(|_| AppError::Internal { request_id })?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let actor_username = r.actor_user_id.and_then(|id| usernames.get(&id).cloned());
                AuditLogDto {
                    id: r.id,
                    actor_user_id: r.actor_user_id,
                    actor_username,
                    action: r.action,
                    resource_type: r.resource_type,
                    resource_id: r.resource_id,
                    request_id: r.request_id,
                    before_data: r.before_data,
                    after_data: r.after_data,
                    created_at: r.created_at,
                }
            })
            .collect())
    }
}
