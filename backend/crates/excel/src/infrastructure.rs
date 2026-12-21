//! nbs-excel Repository 层：全部使用 SeaORM Entity，严禁裸 SQL。

use chrono::{NaiveDate, Utc};
use nbs_app_core::entities::{business_daily, import_batches, import_field_mappings, import_rows};
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect,
};
use uuid::Uuid;

pub struct ExcelRepository;

impl ExcelRepository {
    pub async fn insert_batch<C: ConnectionTrait>(
        conn: &C,
        model: import_batches::ActiveModel,
    ) -> Result<import_batches::Model, DbErr> {
        model.insert(conn).await
    }

    pub async fn update_batch<C: ConnectionTrait>(
        conn: &C,
        model: import_batches::ActiveModel,
    ) -> Result<import_batches::Model, DbErr> {
        model.update(conn).await
    }

    pub async fn find_batch_by_id<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
    ) -> Result<Option<import_batches::Model>, DbErr> {
        import_batches::Entity::find_by_id(id).one(conn).await
    }

    /// 按 SHA-256 哈希查询历史上相同文件的批次（仅用于重复提示，不替代业务幂等校验）。
    pub async fn find_duplicate_by_hash<C: ConnectionTrait>(
        conn: &C,
        file_hash: &str,
        exclude_id: Option<Uuid>,
    ) -> Result<Vec<import_batches::Model>, DbErr> {
        let mut query = import_batches::Entity::find()
            .filter(import_batches::Column::FileHash.eq(file_hash.to_owned()));
        if let Some(eid) = exclude_id {
            query = query.filter(import_batches::Column::Id.ne(eid));
        }
        query
            .order_by_desc(import_batches::Column::CreatedAt)
            .limit(10)
            .all(conn)
            .await
    }

    pub async fn list_batches_page(
        db: &DatabaseConnection,
        page: u64,
        page_size: u64,
    ) -> Result<(Vec<import_batches::Model>, i64), DbErr> {
        let query = import_batches::Entity::find();
        let total = query.clone().count(db).await? as i64;
        let offset = (page - 1) * page_size;
        let items = query
            .order_by_desc(import_batches::Column::CreatedAt)
            .offset(offset)
            .limit(page_size)
            .all(db)
            .await?;
        Ok((items, total))
    }

    /// 原子更新批次状态为 CONFIRMED（防并发重复确认幂等控制）。
    pub async fn mark_batch_confirmed_atomic<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
        import_mode: &str,
    ) -> Result<u64, DbErr> {
        let now = Utc::now();
        let res = import_batches::Entity::update_many()
            .col_expr(
                import_batches::Column::Status,
                Expr::value("CONFIRMED".to_owned()),
            )
            .col_expr(
                import_batches::Column::ImportMode,
                Expr::value(import_mode.to_owned()),
            )
            .col_expr(import_batches::Column::ConfirmedAt, Expr::value(Some(now)))
            .col_expr(import_batches::Column::UpdatedAt, Expr::value(now))
            .filter(import_batches::Column::Id.eq(id))
            .filter(import_batches::Column::Status.is_not_in(["CONFIRMED", "CANCELLED", "FAILED"]))
            .exec(conn)
            .await?;
        Ok(res.rows_affected)
    }

    /// 原子更新批次状态为 CANCELLED（已确认或已取消不可重复取消）。
    pub async fn mark_batch_cancelled_atomic<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
    ) -> Result<u64, DbErr> {
        let now = Utc::now();
        let res = import_batches::Entity::update_many()
            .col_expr(
                import_batches::Column::Status,
                Expr::value("CANCELLED".to_owned()),
            )
            .col_expr(import_batches::Column::UpdatedAt, Expr::value(now))
            .filter(import_batches::Column::Id.eq(id))
            .filter(import_batches::Column::Status.is_not_in(["CONFIRMED", "CANCELLED"]))
            .exec(conn)
            .await?;
        Ok(res.rows_affected)
    }

    pub async fn insert_row<C: ConnectionTrait>(
        conn: &C,
        model: import_rows::ActiveModel,
    ) -> Result<import_rows::Model, DbErr> {
        model.insert(conn).await
    }

    pub async fn update_row<C: ConnectionTrait>(
        conn: &C,
        model: import_rows::ActiveModel,
    ) -> Result<import_rows::Model, DbErr> {
        model.update(conn).await
    }

    pub async fn list_rows_by_batch<C: ConnectionTrait>(
        conn: &C,
        batch_id: Uuid,
    ) -> Result<Vec<import_rows::Model>, DbErr> {
        import_rows::Entity::find()
            .filter(import_rows::Column::BatchId.eq(batch_id))
            .order_by_asc(import_rows::Column::RowNumber)
            .all(conn)
            .await
    }

    pub async fn find_daily_by_store_date<C: ConnectionTrait>(
        conn: &C,
        store_id: Uuid,
        business_date: NaiveDate,
    ) -> Result<Option<business_daily::Model>, DbErr> {
        business_daily::Entity::find()
            .filter(business_daily::Column::StoreId.eq(store_id))
            .filter(business_daily::Column::BusinessDate.eq(business_date))
            .one(conn)
            .await
    }

    pub async fn bump_daily_version<C: ConnectionTrait>(
        conn: &C,
        daily_id: Uuid,
        expected_version: i32,
    ) -> Result<u64, DbErr> {
        let res = business_daily::Entity::update_many()
            .col_expr(
                business_daily::Column::Version,
                Expr::col(business_daily::Column::Version).add(1),
            )
            .col_expr(business_daily::Column::UpdatedAt, Expr::value(Utc::now()))
            .filter(business_daily::Column::Id.eq(daily_id))
            .filter(business_daily::Column::Version.eq(expected_version))
            .exec(conn)
            .await?;
        Ok(res.rows_affected)
    }

    pub async fn list_field_mappings(
        db: &DatabaseConnection,
        source_system: &str,
        template_code: &str,
    ) -> Result<Vec<import_field_mappings::Model>, DbErr> {
        import_field_mappings::Entity::find()
            .filter(import_field_mappings::Column::SourceSystem.eq(source_system.to_owned()))
            .filter(import_field_mappings::Column::TemplateCode.eq(template_code.to_owned()))
            .filter(import_field_mappings::Column::Enabled.eq(true))
            .order_by_desc(import_field_mappings::Column::Version)
            .all(db)
            .await
    }
}
