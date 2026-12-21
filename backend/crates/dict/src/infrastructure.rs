//! nbs-dict 基础设施层：基于 SeaORM Entity 的字典类型与字典项仓储（零手写 SQL）。

use nbs_app_core::entities::{dict_items, dict_types};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DbErr, EntityTrait, Order,
    PaginatorTrait, QueryFilter, QueryOrder,
};
use std::collections::HashMap;
use uuid::Uuid;

pub struct DictRepository;

impl DictRepository {
    /// 查询字典类型列表（支持编码/名称模糊检索与状态筛选）。
    pub async fn list_types<C: ConnectionTrait>(
        db: &C,
        keyword: Option<&str>,
        status: Option<&str>,
    ) -> Result<Vec<dict_types::Model>, DbErr> {
        let mut query = dict_types::Entity::find();
        if let Some(st) = status.map(str::trim).filter(|s| !s.is_empty()) {
            query = query.filter(dict_types::Column::Status.eq(st));
        }
        if let Some(kw) = keyword.map(str::trim).filter(|s| !s.is_empty()) {
            let pattern = format!("%{kw}%");
            query = query.filter(
                Condition::any()
                    .add(dict_types::Column::DictCode.like(&pattern))
                    .add(dict_types::Column::DictName.like(&pattern)),
            );
        }
        query
            .order_by(dict_types::Column::IsSystem, Order::Desc)
            .order_by(dict_types::Column::DictCode, Order::Asc)
            .all(db)
            .await
    }

    pub async fn find_type_by_id<C: ConnectionTrait>(
        db: &C,
        id: Uuid,
    ) -> Result<Option<dict_types::Model>, DbErr> {
        dict_types::Entity::find_by_id(id).one(db).await
    }

    pub async fn find_type_by_code<C: ConnectionTrait>(
        db: &C,
        dict_code: &str,
    ) -> Result<Option<dict_types::Model>, DbErr> {
        dict_types::Entity::find()
            .filter(dict_types::Column::DictCode.eq(dict_code))
            .one(db)
            .await
    }

    pub async fn count_items_by_type<C: ConnectionTrait>(
        db: &C,
        type_ids: &[Uuid],
    ) -> Result<HashMap<Uuid, i64>, DbErr> {
        if type_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let rows = dict_items::Entity::find()
            .filter(dict_items::Column::DictTypeId.is_in(type_ids.to_vec()))
            .all(db)
            .await?;
        let mut counts: HashMap<Uuid, i64> = HashMap::new();
        for row in rows {
            *counts.entry(row.dict_type_id).or_insert(0) += 1;
        }
        Ok(counts)
    }

    pub async fn insert_type<C: ConnectionTrait>(
        db: &C,
        model: dict_types::ActiveModel,
    ) -> Result<dict_types::Model, DbErr> {
        model.insert(db).await
    }

    pub async fn update_type<C: ConnectionTrait>(
        db: &C,
        model: dict_types::ActiveModel,
    ) -> Result<dict_types::Model, DbErr> {
        model.update(db).await
    }

    pub async fn delete_type<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<u64, DbErr> {
        let res = dict_types::Entity::delete_by_id(id).exec(db).await?;
        Ok(res.rows_affected)
    }

    pub async fn list_items<C: ConnectionTrait>(
        db: &C,
        dict_type_id: Uuid,
        only_active: bool,
    ) -> Result<Vec<dict_items::Model>, DbErr> {
        let mut query =
            dict_items::Entity::find().filter(dict_items::Column::DictTypeId.eq(dict_type_id));
        if only_active {
            query = query.filter(dict_items::Column::Status.eq("ACTIVE"));
        }
        query
            .order_by(dict_items::Column::SortOrder, Order::Asc)
            .order_by(dict_items::Column::CreatedAt, Order::Asc)
            .all(db)
            .await
    }

    pub async fn find_item_by_id<C: ConnectionTrait>(
        db: &C,
        id: Uuid,
    ) -> Result<Option<dict_items::Model>, DbErr> {
        dict_items::Entity::find_by_id(id).one(db).await
    }

    pub async fn find_item_by_type_and_value<C: ConnectionTrait>(
        db: &C,
        dict_type_id: Uuid,
        item_value: &str,
    ) -> Result<Option<dict_items::Model>, DbErr> {
        dict_items::Entity::find()
            .filter(dict_items::Column::DictTypeId.eq(dict_type_id))
            .filter(dict_items::Column::ItemValue.eq(item_value))
            .one(db)
            .await
    }

    /// 同一字典类型仅保留一个默认项：当新设为默认项时清除其余默认标记。
    pub async fn clear_other_defaults<C: ConnectionTrait>(
        db: &C,
        dict_type_id: Uuid,
        exclude_id: Option<Uuid>,
    ) -> Result<(), DbErr> {
        let mut query = dict_items::Entity::update_many()
            .col_expr(
                dict_items::Column::IsDefault,
                sea_orm::sea_query::Expr::value(false),
            )
            .filter(dict_items::Column::DictTypeId.eq(dict_type_id))
            .filter(dict_items::Column::IsDefault.eq(true));
        if let Some(ex_id) = exclude_id {
            query = query.filter(dict_items::Column::Id.ne(ex_id));
        }
        query.exec(db).await?;
        Ok(())
    }

    pub async fn insert_item<C: ConnectionTrait>(
        db: &C,
        model: dict_items::ActiveModel,
    ) -> Result<dict_items::Model, DbErr> {
        model.insert(db).await
    }

    pub async fn update_item<C: ConnectionTrait>(
        db: &C,
        model: dict_items::ActiveModel,
    ) -> Result<dict_items::Model, DbErr> {
        model.update(db).await
    }

    pub async fn delete_item<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<u64, DbErr> {
        let res = dict_items::Entity::delete_by_id(id).exec(db).await?;
        Ok(res.rows_affected)
    }

    pub async fn count_types<C: ConnectionTrait>(db: &C) -> Result<u64, DbErr> {
        dict_types::Entity::find().count(db).await
    }
}
