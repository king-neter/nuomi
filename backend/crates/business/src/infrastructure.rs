//! business Repository（SeaORM Entity，等价于 Java Mapper/Repository，零裸 SQL）。

use app_core::entities::{
    business_daily, daily_metrics, daily_report_reviews, report_adjustments, stores, users,
};
use chrono::{NaiveDate, Utc};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
};
use std::collections::HashMap;
use uuid::Uuid;

use crate::calc::DailyRawInput;

pub struct StoreRepository;

impl StoreRepository {
    pub async fn list_all(db: &DatabaseConnection) -> Result<Vec<stores::Model>, DbErr> {
        stores::Entity::find()
            .order_by_asc(stores::Column::StoreCode)
            .all(db)
            .await
    }

    pub async fn find_first(db: &DatabaseConnection) -> Result<Option<stores::Model>, DbErr> {
        stores::Entity::find()
            .order_by_asc(stores::Column::CreatedAt)
            .one(db)
            .await
    }

    pub async fn find_by_id<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
    ) -> Result<Option<stores::Model>, DbErr> {
        stores::Entity::find_by_id(id).one(conn).await
    }

    pub async fn count_all(db: &DatabaseConnection) -> Result<i64, DbErr> {
        Ok(stores::Entity::find().count(db).await? as i64)
    }
}

pub struct DailyRepository;

impl DailyRepository {
    pub async fn find_by_id<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
    ) -> Result<Option<business_daily::Model>, DbErr> {
        business_daily::Entity::find_by_id(id).one(conn).await
    }

    pub async fn find_metrics<C: ConnectionTrait>(
        conn: &C,
        daily_id: Uuid,
    ) -> Result<Option<daily_metrics::Model>, DbErr> {
        daily_metrics::Entity::find_by_id(daily_id).one(conn).await
    }

    pub async fn list_reviews<C: ConnectionTrait>(
        conn: &C,
        daily_id: Uuid,
    ) -> Result<Vec<daily_report_reviews::Model>, DbErr> {
        daily_report_reviews::Entity::find()
            .filter(daily_report_reviews::Column::DailyId.eq(daily_id))
            .order_by_desc(daily_report_reviews::Column::CreatedAt)
            .all(conn)
            .await
    }

    pub async fn list_page(
        db: &DatabaseConnection,
        date_range: Option<(NaiveDate, NaiveDate)>,
        status: Option<&str>,
        store_id: Option<Uuid>,
        page: u64,
        page_size: u64,
    ) -> Result<(Vec<business_daily::Model>, i64), DbErr> {
        Self::list_page_scoped(db, date_range, status, store_id, None, page, page_size).await
    }

    pub async fn list_page_scoped(
        db: &DatabaseConnection,
        date_range: Option<(NaiveDate, NaiveDate)>,
        status: Option<&str>,
        store_id: Option<Uuid>,
        allowed_created_by: Option<Uuid>,
        page: u64,
        page_size: u64,
    ) -> Result<(Vec<business_daily::Model>, i64), DbErr> {
        let mut query = business_daily::Entity::find();
        if let Some((start, end)) = date_range {
            query = query
                .filter(business_daily::Column::BusinessDate.gte(start))
                .filter(business_daily::Column::BusinessDate.lt(end));
        }
        if let Some(st) = status.map(str::trim).filter(|s| !s.is_empty()) {
            query = query.filter(business_daily::Column::Status.eq(st.to_ascii_uppercase()));
        }
        if let Some(sid) = store_id {
            query = query.filter(business_daily::Column::StoreId.eq(sid));
        }
        if let Some(owner_id) = allowed_created_by {
            query = query.filter(business_daily::Column::CreatedBy.eq(owner_id));
        }
        let total = query.clone().count(db).await? as i64;
        let offset = (page - 1) * page_size;
        let rows = query
            .order_by_desc(business_daily::Column::BusinessDate)
            .offset(offset)
            .limit(page_size)
            .all(db)
            .await?;
        Ok((rows, total))
    }

    pub async fn list_by_month(
        db: &DatabaseConnection,
        start: NaiveDate,
        end: NaiveDate,
        store_id: Option<Uuid>,
    ) -> Result<Vec<business_daily::Model>, DbErr> {
        let mut query = business_daily::Entity::find()
            .filter(business_daily::Column::BusinessDate.gte(start))
            .filter(business_daily::Column::BusinessDate.lt(end));
        if let Some(sid) = store_id {
            query = query.filter(business_daily::Column::StoreId.eq(sid));
        }
        query
            .order_by_asc(business_daily::Column::BusinessDate)
            .all(db)
            .await
    }

    pub async fn insert_daily<C: ConnectionTrait>(
        conn: &C,
        model: business_daily::ActiveModel,
    ) -> Result<business_daily::Model, DbErr> {
        model.insert(conn).await
    }

    pub async fn update_daily<C: ConnectionTrait>(
        conn: &C,
        model: business_daily::ActiveModel,
    ) -> Result<business_daily::Model, DbErr> {
        model.update(conn).await
    }

    /// 乐观锁更新备注与版本号（返回受影响行数，为 0 表示版本冲突）。
    pub async fn update_remark_with_version<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
        expected_version: i32,
        remark: Option<String>,
    ) -> Result<u64, DbErr> {
        let res = business_daily::Entity::update_many()
            .col_expr(
                business_daily::Column::Remark,
                sea_orm::sea_query::Expr::value(remark),
            )
            .col_expr(
                business_daily::Column::Version,
                sea_orm::sea_query::Expr::col(business_daily::Column::Version).add(1),
            )
            .col_expr(
                business_daily::Column::UpdatedAt,
                sea_orm::sea_query::Expr::value(Utc::now()),
            )
            .filter(business_daily::Column::Id.eq(id))
            .filter(business_daily::Column::Version.eq(expected_version))
            .exec(conn)
            .await?;
        Ok(res.rows_affected)
    }

    /// 乐观锁更新状态机与审计字段。
    pub async fn update_status_with_version<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
        expected_version: i32,
        to_status: &str,
        actor_id: Uuid,
        action: &str,
    ) -> Result<u64, DbErr> {
        let now = Utc::now();
        let mut updater = business_daily::Entity::update_many()
            .col_expr(
                business_daily::Column::Status,
                sea_orm::sea_query::Expr::value(to_status.to_owned()),
            )
            .col_expr(
                business_daily::Column::Version,
                sea_orm::sea_query::Expr::col(business_daily::Column::Version).add(1),
            )
            .col_expr(
                business_daily::Column::UpdatedAt,
                sea_orm::sea_query::Expr::value(now),
            )
            .filter(business_daily::Column::Id.eq(id))
            .filter(business_daily::Column::Version.eq(expected_version));

        if action == "SUBMIT" {
            updater = updater
                .col_expr(
                    business_daily::Column::SubmittedBy,
                    sea_orm::sea_query::Expr::value(Some(actor_id)),
                )
                .col_expr(
                    business_daily::Column::SubmittedAt,
                    sea_orm::sea_query::Expr::value(Some(now)),
                );
        } else if action == "APPROVE" {
            updater = updater
                .col_expr(
                    business_daily::Column::ApprovedBy,
                    sea_orm::sea_query::Expr::value(Some(actor_id)),
                )
                .col_expr(
                    business_daily::Column::ApprovedAt,
                    sea_orm::sea_query::Expr::value(Some(now)),
                );
        } else if action == "LOCK" {
            updater = updater.col_expr(
                business_daily::Column::LockedAt,
                sea_orm::sea_query::Expr::value(Some(now)),
            );
        } else if action == "UNLOCK" {
            updater = updater.col_expr(
                business_daily::Column::LockedAt,
                sea_orm::sea_query::Expr::value(Option::<chrono::DateTime<Utc>>::None),
            );
        }

        let res = updater.exec(conn).await?;
        Ok(res.rows_affected)
    }

    pub async fn upsert_metrics<C: ConnectionTrait>(
        conn: &C,
        daily_id: Uuid,
        input: &DailyRawInput,
    ) -> Result<(), DbErr> {
        let now = Utc::now();
        let existing = daily_metrics::Entity::find_by_id(daily_id)
            .one(conn)
            .await?;

        let active = daily_metrics::ActiveModel {
            daily_id: Set(daily_id),
            net_fee_third_party: Set(input.net_fee_third_party),
            net_fee_cash: Set(input.net_fee_cash),
            meituan_amount: Set(input.meituan_amount),
            douyin_amount: Set(input.douyin_amount),
            noodle_sausage_tissue: Set(input.noodle_sausage_tissue),
            snacks: Set(input.snacks),
            fridge_drinks: Set(input.fridge_drinks),
            homemade_goods: Set(input.homemade_goods),
            fried_rice_bowls: Set(input.fried_rice_bowls),
            ice_cream: Set(input.ice_cream),
            errand_cigarette_betelnut: Set(input.errand_cigarette_betelnut),
            water_bar_tea: Set(input.water_bar_tea),
            goods_prize: Set(input.goods_prize),
            goods_voucher_deduction: Set(input.goods_voucher_deduction),
            custom_peripherals: Set(input.custom_peripherals),
            voucher_gift_amount: Set(input.voucher_gift_amount),
            third_party_total: Set(input.third_party_total),
            boss_reward: Set(input.boss_reward),
            recharge_gift: Set(input.recharge_gift),
            consumption_amount: Set(input.net_fee_consumption),
            online_count: Set(input.online_count.max(0)),
            online_duration: Set(input.online_duration),
            drink_cups: Set(input.drink_cups.max(0)),
            new_members: Set(input.new_members.max(0)),
            electricity_usage: Set(input.electricity_usage),
            created_at: Set(existing.as_ref().map_or(now, |m| m.created_at)),
            updated_at: Set(now),
        };

        if existing.is_some() {
            active.update(conn).await?;
        } else {
            active.insert(conn).await?;
        }
        Ok(())
    }

    pub async fn insert_review<C: ConnectionTrait>(
        conn: &C,
        model: daily_report_reviews::ActiveModel,
    ) -> Result<(), DbErr> {
        model.insert(conn).await?;
        Ok(())
    }

    pub async fn insert_adjustment<C: ConnectionTrait>(
        conn: &C,
        model: report_adjustments::ActiveModel,
    ) -> Result<report_adjustments::Model, DbErr> {
        model.insert(conn).await
    }

    pub async fn list_adjustments(
        db: &DatabaseConnection,
        status: Option<&str>,
    ) -> Result<Vec<report_adjustments::Model>, DbErr> {
        let mut query = report_adjustments::Entity::find();
        if let Some(st) = status.map(str::trim).filter(|s| !s.is_empty()) {
            query = query.filter(report_adjustments::Column::Status.eq(st.to_ascii_uppercase()));
        }
        query
            .order_by_desc(report_adjustments::Column::CreatedAt)
            .all(db)
            .await
    }

    pub async fn find_adjustment_by_id<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
    ) -> Result<Option<report_adjustments::Model>, DbErr> {
        report_adjustments::Entity::find_by_id(id).one(conn).await
    }

    /// 原子更新更正申请状态（仅 `PENDING` 可流转，防止并发重复审批）。
    pub async fn update_adjustment_status_if_pending<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
        to_status: &str,
        approved_by: Uuid,
    ) -> Result<u64, DbErr> {
        let now = Utc::now();
        let res = report_adjustments::Entity::update_many()
            .col_expr(
                report_adjustments::Column::Status,
                sea_orm::sea_query::Expr::value(to_status.to_owned()),
            )
            .col_expr(
                report_adjustments::Column::ApprovedBy,
                sea_orm::sea_query::Expr::value(Some(approved_by)),
            )
            .col_expr(
                report_adjustments::Column::ApprovedAt,
                sea_orm::sea_query::Expr::value(Some(now)),
            )
            .filter(report_adjustments::Column::Id.eq(id))
            .filter(report_adjustments::Column::Status.eq("PENDING"))
            .exec(conn)
            .await?;
        Ok(res.rows_affected)
    }

    /// 更正申请批准应用时，乐观锁递增已审核日报版本号（防止并发锁表或修改）。
    pub async fn bump_approved_version_with_lock<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
        expected_version: i32,
    ) -> Result<u64, DbErr> {
        let res = business_daily::Entity::update_many()
            .col_expr(
                business_daily::Column::Version,
                sea_orm::sea_query::Expr::col(business_daily::Column::Version).add(1),
            )
            .col_expr(
                business_daily::Column::UpdatedAt,
                sea_orm::sea_query::Expr::value(Utc::now()),
            )
            .filter(business_daily::Column::Id.eq(id))
            .filter(business_daily::Column::Version.eq(expected_version))
            .filter(business_daily::Column::Status.eq("APPROVED"))
            .exec(conn)
            .await?;
        Ok(res.rows_affected)
    }

    pub async fn load_business_dates(
        db: &DatabaseConnection,
        daily_ids: Vec<Uuid>,
    ) -> Result<HashMap<Uuid, NaiveDate>, DbErr> {
        if daily_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let rows = business_daily::Entity::find()
            .filter(business_daily::Column::Id.is_in(daily_ids))
            .all(db)
            .await?;
        Ok(rows.into_iter().map(|d| (d.id, d.business_date)).collect())
    }

    pub async fn load_display_names(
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
        Ok(rows
            .into_iter()
            .map(|u| {
                let name = u
                    .real_name
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(u.username);
                (u.id, name)
            })
            .collect())
    }
}
