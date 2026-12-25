//! audit Repository（负责 SeaORM 持久化业务变更审计与全链路接口调用审计）。

use app_core::entities::{audit_logs, users};
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
};
use serde_json::Value as JsonValue;
use std::collections::HashMap;
use uuid::Uuid;

pub struct NewAuditLog<'a> {
    pub actor_user_id: Option<Uuid>,
    pub action: &'a str,
    pub resource_type: &'a str,
    pub resource_id: Option<&'a str>,
    pub request_id: Option<&'a str>,
    pub before_data: Option<JsonValue>,
    pub after_data: Option<JsonValue>,
}

/// 全链路接口调用审计写入载荷（出入参须提前完成脱敏与体积截断）。
#[derive(Debug, Clone)]
pub struct NewApiAuditLog {
    pub actor_user_id: Option<Uuid>,
    pub actor_username: Option<String>,
    pub actor_role: Option<String>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub request_id: Option<String>,
    pub client_type: String,
    pub http_method: String,
    pub request_path: String,
    pub request_query: Option<String>,
    pub request_params: Option<JsonValue>,
    pub response_status: i32,
    pub response_body: Option<JsonValue>,
    pub latency_ms: i64,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub device_info: Option<JsonValue>,
}

#[derive(Debug, Clone, Default)]
pub struct AuditListFilter {
    pub action: Option<String>,
    pub client_type: Option<String>,
    pub actor_username: Option<String>,
    pub http_method: Option<String>,
    pub request_path: Option<String>,
    pub response_status: Option<i32>,
}

pub struct AuditRepository;

impl AuditRepository {
    /// 只追加写入 `audit_logs`（业务变更快照）。严禁传入密码、Token 或密钥。
    pub async fn append<C: ConnectionTrait>(conn: &C, entry: NewAuditLog<'_>) -> Result<(), DbErr> {
        let model = audit_logs::ActiveModel {
            id: Set(Uuid::new_v4()),
            actor_user_id: Set(entry.actor_user_id),
            actor_username: Set(None),
            actor_role: Set(None),
            action: Set(entry.action.to_owned()),
            resource_type: Set(entry.resource_type.to_owned()),
            resource_id: Set(entry.resource_id.map(ToOwned::to_owned)),
            request_id: Set(entry.request_id.map(ToOwned::to_owned)),
            client_type: Set(None),
            http_method: Set(None),
            request_path: Set(None),
            request_query: Set(None),
            request_params: Set(None),
            response_status: Set(None),
            response_body: Set(None),
            latency_ms: Set(None),
            ip_address: Set(None),
            user_agent: Set(None),
            device_info: Set(None),
            before_data: Set(entry.before_data),
            after_data: Set(entry.after_data),
            created_at: Set(Utc::now()),
        };
        model.insert(conn).await?;
        Ok(())
    }

    /// 只追加写入 `audit_logs`（全链路接口调用审计）。
    pub async fn append_api_log<C: ConnectionTrait>(
        conn: &C,
        entry: NewApiAuditLog,
    ) -> Result<(), DbErr> {
        let model = audit_logs::ActiveModel {
            id: Set(Uuid::new_v4()),
            actor_user_id: Set(entry.actor_user_id),
            actor_username: Set(entry.actor_username),
            actor_role: Set(entry.actor_role),
            action: Set(entry.action),
            resource_type: Set(entry.resource_type),
            resource_id: Set(entry.resource_id),
            request_id: Set(entry.request_id),
            client_type: Set(Some(entry.client_type)),
            http_method: Set(Some(entry.http_method)),
            request_path: Set(Some(entry.request_path)),
            request_query: Set(entry.request_query),
            request_params: Set(entry.request_params),
            response_status: Set(Some(entry.response_status)),
            response_body: Set(entry.response_body),
            latency_ms: Set(Some(entry.latency_ms)),
            ip_address: Set(entry.ip_address),
            user_agent: Set(entry.user_agent),
            device_info: Set(entry.device_info),
            before_data: Set(None),
            after_data: Set(None),
            created_at: Set(Utc::now()),
        };
        model.insert(conn).await?;
        Ok(())
    }

    pub async fn list_page(
        db: &DatabaseConnection,
        filter: &AuditListFilter,
        page: u64,
        page_size: u64,
    ) -> Result<(Vec<audit_logs::Model>, i64), DbErr> {
        let mut query = audit_logs::Entity::find();
        if let Some(kw) = filter
            .action
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            query = query.filter(audit_logs::Column::Action.contains(kw));
        }
        if let Some(ct) = filter
            .client_type
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            query = query.filter(audit_logs::Column::ClientType.eq(ct));
        }
        if let Some(user) = filter
            .actor_username
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            query = query.filter(audit_logs::Column::ActorUsername.contains(user));
        }
        if let Some(method) = filter
            .http_method
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            query = query.filter(audit_logs::Column::HttpMethod.eq(method.to_ascii_uppercase()));
        }
        if let Some(path) = filter
            .request_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            query = query.filter(audit_logs::Column::RequestPath.contains(path));
        }
        if let Some(status) = filter.response_status {
            query = query.filter(audit_logs::Column::ResponseStatus.eq(status));
        }

        let total = query.clone().count(db).await? as i64;
        let offset = (page - 1) * page_size;
        let items = query
            .order_by_desc(audit_logs::Column::CreatedAt)
            .offset(offset)
            .limit(page_size)
            .all(db)
            .await?;
        Ok((items, total))
    }

    pub async fn list_recent(
        db: &DatabaseConnection,
        limit: u64,
    ) -> Result<Vec<audit_logs::Model>, DbErr> {
        audit_logs::Entity::find()
            .order_by_desc(audit_logs::Column::CreatedAt)
            .limit(limit)
            .all(db)
            .await
    }

    pub async fn count_all(db: &DatabaseConnection) -> Result<i64, DbErr> {
        Ok(audit_logs::Entity::find().count(db).await? as i64)
    }

    pub async fn load_actor_profiles_map(
        db: &DatabaseConnection,
        user_ids: Vec<Uuid>,
    ) -> Result<HashMap<Uuid, (String, Option<String>)>, DbErr> {
        if user_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let rows = users::Entity::find()
            .filter(users::Column::Id.is_in(user_ids))
            .all(db)
            .await?;
        Ok(rows
            .into_iter()
            .map(|u| (u.id, (u.username, u.real_name)))
            .collect())
    }
}
