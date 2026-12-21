//! 字典项表 `dict_items` 的 SeaORM 实体定义。

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "dict_items")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub dict_type_id: Uuid,
    pub item_label: String,
    pub item_value: String,
    pub sort_order: i32,
    pub tag_color: Option<String>,
    pub is_default: bool,
    pub status: String,
    pub remark: Option<String>,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
