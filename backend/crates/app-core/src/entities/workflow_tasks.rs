//! 审批流任务表 `workflow_tasks` 的 SeaORM 实体定义。

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "workflow_tasks")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub instance_id: Uuid,
    pub node_id: Uuid,
    pub node_order: i32,
    pub node_name_snapshot: String,
    pub approver_type: String,
    pub approver_ref: String,
    pub scope_mode: String,
    pub assignee_user_id: Option<Uuid>,
    pub status: String,
    pub comment: Option<String>,
    pub created_at: DateTimeUtc,
    pub handled_at: Option<DateTimeUtc>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
