//! 审批流实例表 `workflow_instances` 的 SeaORM 实体定义。

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "workflow_instances")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub definition_id: Uuid,
    pub definition_version: i32,
    pub biz_type: String,
    pub biz_id: Uuid,
    pub store_id: Option<Uuid>,
    pub submitted_by: Option<Uuid>,
    pub current_node_order: i32,
    pub status: String,
    pub version: i32,
    pub started_at: DateTimeUtc,
    pub finished_at: Option<DateTimeUtc>,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
