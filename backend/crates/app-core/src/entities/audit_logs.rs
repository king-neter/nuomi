//! 审计日志表 `audit_logs` 的 SeaORM 实体定义（涵盖业务变更快照与全链路接口调用留痕）。

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "audit_logs")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub actor_user_id: Option<Uuid>,
    pub actor_username: Option<String>,
    pub actor_role: Option<String>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub request_id: Option<String>,
    pub client_type: Option<String>,
    pub http_method: Option<String>,
    pub request_path: Option<String>,
    pub request_query: Option<String>,
    pub request_params: Option<Json>,
    pub response_status: Option<i32>,
    pub response_body: Option<Json>,
    pub latency_ms: Option<i64>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub device_info: Option<Json>,
    pub before_data: Option<Json>,
    pub after_data: Option<Json>,
    pub created_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
