//! nbs-user Repository（SeaORM Entity，等价于 Java Mapper/Repository）。

use chrono::Utc;
use nbs_app_core::entities::{roles, user_roles, users};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, DbErr,
    EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
};
use std::collections::HashMap;
use uuid::Uuid;

pub struct UserRepository;

impl UserRepository {
    pub async fn find_by_id<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
    ) -> Result<Option<users::Model>, DbErr> {
        users::Entity::find_by_id(id).one(conn).await
    }

    pub async fn list_page(
        db: &DatabaseConnection,
        keyword: Option<&str>,
        page: u64,
        page_size: u64,
    ) -> Result<(Vec<users::Model>, i64), DbErr> {
        let mut query = users::Entity::find();
        if let Some(kw) = keyword.map(str::trim).filter(|s| !s.is_empty()) {
            query = query.filter(
                Condition::any()
                    .add(users::Column::Username.contains(kw))
                    .add(users::Column::RealName.contains(kw))
                    .add(users::Column::Phone.contains(kw)),
            );
        }
        let total = query.clone().count(db).await? as i64;
        let offset = (page - 1) * page_size;
        let items = query
            .order_by_desc(users::Column::CreatedAt)
            .offset(offset)
            .limit(page_size)
            .all(db)
            .await?;
        Ok((items, total))
    }

    pub async fn insert<C: ConnectionTrait>(
        conn: &C,
        model: users::ActiveModel,
    ) -> Result<users::Model, DbErr> {
        model.insert(conn).await
    }

    pub async fn update_profile<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
        real_name: Option<String>,
        phone: Option<String>,
    ) -> Result<users::Model, DbErr> {
        let active = users::ActiveModel {
            id: Set(id),
            real_name: Set(real_name),
            phone: Set(phone),
            updated_at: Set(Utc::now()),
            ..Default::default()
        };
        active.update(conn).await
    }

    pub async fn update_status_and_bump_version<C: ConnectionTrait>(
        conn: &C,
        user: &users::Model,
        next_status: &str,
    ) -> Result<users::Model, DbErr> {
        let reset_lock = next_status == "ACTIVE";
        let active = users::ActiveModel {
            id: Set(user.id),
            status: Set(next_status.to_owned()),
            permission_version: Set(user.permission_version + 1),
            failed_login_count: Set(if reset_lock {
                0
            } else {
                user.failed_login_count
            }),
            locked_until: Set(if reset_lock { None } else { user.locked_until }),
            updated_at: Set(Utc::now()),
            ..Default::default()
        };
        active.update(conn).await
    }

    pub async fn bump_permission_version<C: ConnectionTrait>(
        conn: &C,
        user: &users::Model,
    ) -> Result<(), DbErr> {
        let active = users::ActiveModel {
            id: Set(user.id),
            permission_version: Set(user.permission_version + 1),
            updated_at: Set(Utc::now()),
            ..Default::default()
        };
        active.update(conn).await?;
        Ok(())
    }

    pub async fn find_super_admin_role<C: ConnectionTrait>(
        conn: &C,
    ) -> Result<Option<roles::Model>, DbErr> {
        roles::Entity::find()
            .filter(roles::Column::RoleCode.eq("SUPER_ADMIN"))
            .one(conn)
            .await
    }

    pub async fn count_active_users_for_role<C: ConnectionTrait>(
        conn: &C,
        role_id: Uuid,
    ) -> Result<u64, DbErr> {
        let binds = user_roles::Entity::find()
            .filter(user_roles::Column::RoleId.eq(role_id))
            .all(conn)
            .await?;
        if binds.is_empty() {
            return Ok(0);
        }
        let user_ids: Vec<Uuid> = binds.into_iter().map(|b| b.user_id).collect();
        users::Entity::find()
            .filter(users::Column::Id.is_in(user_ids))
            .filter(users::Column::Status.eq("ACTIVE"))
            .count(conn)
            .await
    }

    pub async fn load_roles_for_users(
        db: &DatabaseConnection,
        user_ids: &[Uuid],
    ) -> Result<HashMap<Uuid, Vec<roles::Model>>, DbErr> {
        if user_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let binds = user_roles::Entity::find()
            .filter(user_roles::Column::UserId.is_in(user_ids.to_vec()))
            .all(db)
            .await?;
        if binds.is_empty() {
            return Ok(HashMap::new());
        }
        let role_ids: Vec<Uuid> = binds.iter().map(|b| b.role_id).collect();
        let role_map: HashMap<Uuid, roles::Model> = roles::Entity::find()
            .filter(roles::Column::Id.is_in(role_ids))
            .all(db)
            .await?
            .into_iter()
            .map(|r| (r.id, r))
            .collect();

        let mut grouped: HashMap<Uuid, Vec<roles::Model>> = HashMap::new();
        for bind in binds {
            if let Some(role) = role_map.get(&bind.role_id) {
                grouped.entry(bind.user_id).or_default().push(role.clone());
            }
        }
        for list in grouped.values_mut() {
            list.sort_by(|a, b| a.role_code.cmp(&b.role_code));
        }
        Ok(grouped)
    }

    pub async fn replace_roles<C: ConnectionTrait>(
        conn: &C,
        user_id: Uuid,
        role_ids: &[Uuid],
        assigned_by: Uuid,
    ) -> Result<(), DbErr> {
        user_roles::Entity::delete_many()
            .filter(user_roles::Column::UserId.eq(user_id))
            .exec(conn)
            .await?;

        for role_id in role_ids {
            let bind = user_roles::ActiveModel {
                user_id: Set(user_id),
                role_id: Set(*role_id),
                assigned_by: Set(Some(assigned_by)),
                created_at: Set(Utc::now()),
            };
            bind.insert(conn).await?;
        }
        Ok(())
    }

    pub async fn count_all_and_active(db: &DatabaseConnection) -> Result<(i64, i64), DbErr> {
        let total = users::Entity::find().count(db).await? as i64;
        let active = users::Entity::find()
            .filter(users::Column::Status.eq("ACTIVE"))
            .count(db)
            .await? as i64;
        Ok((total, active))
    }
}
