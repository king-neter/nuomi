//! nbs-audit Repository（仅负责 SeaORM 持久化，等价于 Java Mapper/Repository）。

use chrono::Utc;
use nbs_app_core::entities::{audit_logs, users};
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

pub struct AuditRepository;

impl AuditRepository {
    /// 只追加写入 `audit_logs`。严禁传入密码、Token 或密钥。
    pub async fn append<C: ConnectionTrait>(conn: &C, entry: NewAuditLog<'_>) -> Result<(), DbErr> {
        let model = audit_logs::ActiveModel {
            id: Set(Uuid::new_v4()),
            actor_user_id: Set(entry.actor_user_id),
            action: Set(entry.action.to_owned()),
            resource_type: Set(entry.resource_type.to_owned()),
            resource_id: Set(entry.resource_id.map(ToOwned::to_owned)),
            request_id: Set(entry.request_id.map(ToOwned::to_owned)),
            before_data: Set(entry.before_data),
            after_data: Set(entry.after_data),
            created_at: Set(Utc::now()),
        };
        model.insert(conn).await?;
        Ok(())
    }

    pub async fn list_page(
        db: &DatabaseConnection,
        action_keyword: Option<&str>,
        page: u64,
        page_size: u64,
    ) -> Result<(Vec<audit_logs::Model>, i64), DbErr> {
        let mut query = audit_logs::Entity::find();
        if let Some(kw) = action_keyword.map(str::trim).filter(|s| !s.is_empty()) {
            query = query.filter(audit_logs::Column::Action.contains(kw));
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

    pub async fn load_usernames_map(
        db: &DatabaseConnection,
        user_ids: Vec<Uuid>,
    ) -> Result<HashMap<Uuid, String>, DbErr> {
        if user_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let rows = users::Entity::find()
            .filter(users::Column::Id.is_in(user_ids))
            .all(db)
            .await?;
        Ok(rows.into_iter().map(|u| (u.id, u.username)).collect())
    }
}
