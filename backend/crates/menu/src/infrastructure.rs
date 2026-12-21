//! nbs-menu Repository（SeaORM Entity，零裸 SQL）。

use chrono::Utc;
use nbs_app_core::entities::{menus, role_menus, roles, user_roles};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder, Set,
};
use std::collections::BTreeSet;
use uuid::Uuid;

pub struct MenuRepository;

impl MenuRepository {
    pub async fn list_by_platform(
        db: &DatabaseConnection,
        platform: &str,
    ) -> Result<Vec<menus::Model>, DbErr> {
        menus::Entity::find()
            .filter(menus::Column::Platform.eq(platform))
            .order_by_asc(menus::Column::SortOrder)
            .order_by_asc(menus::Column::MenuCode)
            .all(db)
            .await
    }

    pub async fn list_for_user(
        db: &DatabaseConnection,
        user_id: Uuid,
        platform: &str,
    ) -> Result<Vec<menus::Model>, DbErr> {
        let ur_binds = user_roles::Entity::find()
            .filter(user_roles::Column::UserId.eq(user_id))
            .all(db)
            .await?;
        if ur_binds.is_empty() {
            return Ok(vec![]);
        }
        let role_ids: Vec<Uuid> = ur_binds.into_iter().map(|b| b.role_id).collect();
        let active_role_ids: Vec<Uuid> = roles::Entity::find()
            .filter(roles::Column::Id.is_in(role_ids))
            .filter(roles::Column::Status.eq("ACTIVE"))
            .all(db)
            .await?
            .into_iter()
            .map(|r| r.id)
            .collect();
        if active_role_ids.is_empty() {
            return Ok(vec![]);
        }

        let menu_ids: BTreeSet<Uuid> = role_menus::Entity::find()
            .filter(role_menus::Column::RoleId.is_in(active_role_ids))
            .all(db)
            .await?
            .into_iter()
            .map(|rm| rm.menu_id)
            .collect();
        if menu_ids.is_empty() {
            return Ok(vec![]);
        }

        menus::Entity::find()
            .filter(menus::Column::Id.is_in(menu_ids))
            .filter(menus::Column::Platform.eq(platform))
            .order_by_asc(menus::Column::SortOrder)
            .order_by_asc(menus::Column::MenuCode)
            .all(db)
            .await
    }

    pub async fn find_by_id<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
    ) -> Result<Option<menus::Model>, DbErr> {
        menus::Entity::find_by_id(id).one(conn).await
    }

    pub async fn max_version_for_platform<C: ConnectionTrait>(
        conn: &C,
        platform: &str,
    ) -> Result<i32, DbErr> {
        let rows = menus::Entity::find()
            .filter(menus::Column::Platform.eq(platform))
            .all(conn)
            .await?;
        Ok(rows.into_iter().map(|m| m.menu_version).max().unwrap_or(0))
    }

    pub async fn insert<C: ConnectionTrait>(
        conn: &C,
        model: menus::ActiveModel,
    ) -> Result<menus::Model, DbErr> {
        model.insert(conn).await
    }

    pub async fn update<C: ConnectionTrait>(
        conn: &C,
        model: menus::ActiveModel,
    ) -> Result<menus::Model, DbErr> {
        model.update(conn).await
    }

    pub async fn grant_to_super_admin<C: ConnectionTrait>(
        conn: &C,
        menu_id: Uuid,
    ) -> Result<(), DbErr> {
        if let Some(sa) = roles::Entity::find()
            .filter(roles::Column::RoleCode.eq("SUPER_ADMIN"))
            .one(conn)
            .await?
        {
            let bind = role_menus::ActiveModel {
                role_id: Set(sa.id),
                menu_id: Set(menu_id),
                created_at: Set(Utc::now()),
            };
            let _ = bind.insert(conn).await;
        }
        Ok(())
    }

    pub async fn delete_by_id<C: ConnectionTrait>(conn: &C, id: Uuid) -> Result<(), DbErr> {
        menus::Entity::delete_by_id(id).exec(conn).await?;
        Ok(())
    }

    pub async fn count_by_platform(db: &DatabaseConnection, platform: &str) -> Result<i64, DbErr> {
        Ok(menus::Entity::find()
            .filter(menus::Column::Platform.eq(platform))
            .count(db)
            .await? as i64)
    }

    pub async fn find_role_by_id<C: ConnectionTrait>(
        conn: &C,
        role_id: Uuid,
    ) -> Result<Option<roles::Model>, DbErr> {
        roles::Entity::find_by_id(role_id).one(conn).await
    }

    pub async fn list_role_menu_ids<C: ConnectionTrait>(
        conn: &C,
        role_id: Uuid,
    ) -> Result<Vec<Uuid>, DbErr> {
        let mut ids: Vec<Uuid> = role_menus::Entity::find()
            .filter(role_menus::Column::RoleId.eq(role_id))
            .all(conn)
            .await?
            .into_iter()
            .map(|rm| rm.menu_id)
            .collect();
        ids.sort();
        Ok(ids)
    }

    pub async fn count_existing_menus<C: ConnectionTrait>(
        conn: &C,
        menu_ids: &[Uuid],
    ) -> Result<u64, DbErr> {
        if menu_ids.is_empty() {
            return Ok(0);
        }
        menus::Entity::find()
            .filter(menus::Column::Id.is_in(menu_ids.to_vec()))
            .count(conn)
            .await
    }

    pub async fn replace_role_menus<C: ConnectionTrait>(
        conn: &C,
        role_id: Uuid,
        menu_ids: &[Uuid],
    ) -> Result<(), DbErr> {
        role_menus::Entity::delete_many()
            .filter(role_menus::Column::RoleId.eq(role_id))
            .exec(conn)
            .await?;

        let now = Utc::now();
        for menu_id in menu_ids {
            let bind = role_menus::ActiveModel {
                role_id: Set(role_id),
                menu_id: Set(*menu_id),
                created_at: Set(now),
            };
            bind.insert(conn).await?;
        }
        Ok(())
    }

    pub async fn bump_menu_versions<C: ConnectionTrait>(
        conn: &C,
        menu_ids: &[Uuid],
    ) -> Result<(), DbErr> {
        if menu_ids.is_empty() {
            return Ok(());
        }
        menus::Entity::update_many()
            .col_expr(
                menus::Column::MenuVersion,
                sea_orm::sea_query::Expr::col(menus::Column::MenuVersion).add(1),
            )
            .col_expr(
                menus::Column::UpdatedAt,
                sea_orm::sea_query::Expr::value(Utc::now()),
            )
            .filter(menus::Column::Id.is_in(menu_ids.to_vec()))
            .exec(conn)
            .await?;
        Ok(())
    }
}
