//! audit Application Service（审计日志写入与多条件分页查询）。

use chrono::{DateTime, Utc};
use common::AppError;
use sea_orm::{ConnectionTrait, DatabaseConnection};
use serde::Serialize;
use serde_json::Value as JsonValue;
use uuid::Uuid;

use crate::infrastructure::{AuditListFilter, AuditRepository, NewApiAuditLog, NewAuditLog};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogDto {
    pub id: Uuid,
    pub actor_user_id: Option<Uuid>,
    pub actor_username: Option<String>,
    pub actor_display_name: Option<String>,
    pub actor_role: Option<String>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub request_id: Option<String>,
    pub client_type: Option<String>,
    pub http_method: Option<String>,
    pub request_path: Option<String>,
    pub request_query: Option<String>,
    pub request_params: Option<JsonValue>,
    pub response_status: Option<i32>,
    pub response_body: Option<JsonValue>,
    pub latency_ms: Option<i64>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub device_info: Option<JsonValue>,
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
    /// 记录业务变更审计日志；写入失败记录错误日志，不暴露内部细节。
    pub async fn record<C: ConnectionTrait>(conn: &C, entry: NewAuditLog<'_>) {
        let action = entry.action;
        let resource_type = entry.resource_type;
        if let Err(err) = AuditRepository::append(conn, entry).await {
            tracing::error!(error = %err, action, resource_type, "failed to append audit_logs");
        }
    }

    /// 记录全链路接口调用审计日志；写入失败仅记错误日志，绝不阻塞业务响应。
    pub async fn record_api_call(db: &DatabaseConnection, entry: NewApiAuditLog) {
        let method = entry.http_method.clone();
        let path = entry.request_path.clone();
        if let Err(err) = AuditRepository::append_api_log(db, entry).await {
            tracing::error!(error = %err, method, path, "failed to append api audit log");
        }
    }

    pub async fn list_page(
        db: &DatabaseConnection,
        filter: &AuditListFilter,
        page: u64,
        page_size: u64,
        request_id: Option<String>,
    ) -> Result<AuditListResponse, AppError> {
        let page = page.max(1);
        let page_size = page_size.clamp(1, 100);
        let (rows, total) = AuditRepository::list_page(db, filter, page, page_size)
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
        rows: Vec<app_core::entities::audit_logs::Model>,
        request_id: Option<String>,
    ) -> Result<Vec<AuditLogDto>, AppError> {
        let mut actor_ids: Vec<Uuid> = rows.iter().filter_map(|r| r.actor_user_id).collect();
        actor_ids.sort_unstable();
        actor_ids.dedup();
        let profiles = AuditRepository::load_actor_profiles_map(db, actor_ids)
            .await
            .map_err(|_| AppError::Internal { request_id })?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let profile = r.actor_user_id.and_then(|id| profiles.get(&id));
                let actor_username = r
                    .actor_username
                    .or_else(|| profile.map(|(username, _)| username.clone()));
                let actor_display_name = profile
                    .and_then(|(_, real_name)| {
                        real_name
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(ToOwned::to_owned)
                    })
                    .or_else(|| actor_username.clone());
                AuditLogDto {
                    id: r.id,
                    actor_user_id: r.actor_user_id,
                    actor_username,
                    actor_display_name,
                    actor_role: r.actor_role,
                    action: r.action,
                    resource_type: r.resource_type,
                    resource_id: r.resource_id,
                    request_id: r.request_id,
                    client_type: r.client_type,
                    http_method: r.http_method,
                    request_path: r.request_path,
                    request_query: r.request_query,
                    request_params: r.request_params,
                    response_status: r.response_status,
                    response_body: r.response_body,
                    latency_ms: r.latency_ms,
                    ip_address: r.ip_address,
                    user_agent: r.user_agent,
                    device_info: r.device_info,
                    before_data: r.before_data,
                    after_data: r.after_data,
                    created_at: r.created_at,
                }
            })
            .collect())
    }
}
