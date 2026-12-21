//! nbs-rbac Repository（SeaORM Entity，零裸 SQL）。

use chrono::Utc;
use nbs_app_core::entities::{
    permissions, role_data_scopes, role_menus, role_permissions, roles, user_roles, users,
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder, Set,
};
use uuid::Uuid;

pub struct RbacRepository;

impl RbacRepository {
    pub async fn list_roles(db: &DatabaseConnection) -> Result<Vec<roles::Model>, DbErr> {
        roles::Entity::find()
            .order_by_desc(roles::Column::IsSystem)
            .order_by_asc(roles::Column::RoleCode)
            .all(db)
            .await
    }

    pub async fn find_role_by_id<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
    ) -> Result<Option<roles::Model>, DbErr> {
        roles::Entity::find_by_id(id).one(conn).await
    }

    pub async fn insert_role<C: ConnectionTrait>(
        conn: &C,
        model: roles::ActiveModel,
    ) -> Result<roles::Model, DbErr> {
        model.insert(conn).await
    }

    pub async fn update_role<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
        role_name: String,
        description: Option<String>,
    ) -> Result<roles::Model, DbErr> {
        let active = roles::ActiveModel {
            id: Set(id),
            role_name: Set(role_name),
            description: Set(description),
            updated_at: Set(Utc::now()),
            ..Default::default()
        };
        active.update(conn).await
    }

    pub async fn delete_role<C: ConnectionTrait>(conn: &C, id: Uuid) -> Result<(), DbErr> {
        roles::Entity::delete_by_id(id).exec(conn).await?;
        Ok(())
    }

    pub async fn count_role_users(db: &DatabaseConnection, role_id: Uuid) -> Result<u64, DbErr> {
        user_roles::Entity::find()
            .filter(user_roles::Column::RoleId.eq(role_id))
            .count(db)
            .await
    }

    pub async fn count_role_permissions(
        db: &DatabaseConnection,
        role_id: Uuid,
    ) -> Result<u64, DbErr> {
        role_permissions::Entity::find()
            .filter(role_permissions::Column::RoleId.eq(role_id))
            .count(db)
            .await
    }

    pub async fn list_role_data_scopes(
        db: &DatabaseConnection,
        role_id: Uuid,
    ) -> Result<Vec<role_data_scopes::Model>, DbErr> {
        role_data_scopes::Entity::find()
            .filter(role_data_scopes::Column::RoleId.eq(role_id))
            .order_by_asc(role_data_scopes::Column::ResourceCode)
            .all(db)
            .await
    }

    pub async fn list_all_permissions(
        db: &DatabaseConnection,
    ) -> Result<Vec<permissions::Model>, DbErr> {
        permissions::Entity::find()
            .order_by_asc(permissions::Column::PermissionCode)
            .all(db)
            .await
    }

    pub async fn list_role_permission_codes(
        db: &DatabaseConnection,
        role_id: Uuid,
    ) -> Result<Vec<String>, DbErr> {
        let binds = role_permissions::Entity::find()
            .filter(role_permissions::Column::RoleId.eq(role_id))
            .all(db)
            .await?;
        if binds.is_empty() {
            return Ok(vec![]);
        }
        let perm_ids: Vec<Uuid> = binds.into_iter().map(|b| b.permission_id).collect();
        let mut codes: Vec<String> = permissions::Entity::find()
            .filter(permissions::Column::Id.is_in(perm_ids))
            .all(db)
            .await?
            .into_iter()
            .map(|p| p.permission_code)
            .collect();
        codes.sort();
        Ok(codes)
    }

    pub async fn replace_role_permissions<C: ConnectionTrait>(
        conn: &C,
        role_id: Uuid,
        permission_codes: &[String],
    ) -> Result<(), DbErr> {
        role_permissions::Entity::delete_many()
            .filter(role_permissions::Column::RoleId.eq(role_id))
            .exec(conn)
            .await?;

        if permission_codes.is_empty() {
            return Ok(());
        }

        let perms = permissions::Entity::find()
            .filter(permissions::Column::PermissionCode.is_in(permission_codes.to_vec()))
            .all(conn)
            .await?;

        let now = Utc::now();
        for p in perms {
            let bind = role_permissions::ActiveModel {
                role_id: Set(role_id),
                permission_id: Set(p.id),
                created_at: Set(now),
            };
            bind.insert(conn).await?;
        }
        Ok(())
    }

    pub async fn bump_users_version_for_role<C: ConnectionTrait>(
        conn: &C,
        role_id: Uuid,
    ) -> Result<(), DbErr> {
        let binds = user_roles::Entity::find()
            .filter(user_roles::Column::RoleId.eq(role_id))
            .all(conn)
            .await?;
        if binds.is_empty() {
            return Ok(());
        }
        let user_ids: Vec<Uuid> = binds.into_iter().map(|b| b.user_id).collect();
        let list = users::Entity::find()
            .filter(users::Column::Id.is_in(user_ids))
            .all(conn)
            .await?;
        let now = Utc::now();
        for u in list {
            let active = users::ActiveModel {
                id: Set(u.id),
                permission_version: Set(u.permission_version + 1),
                updated_at: Set(now),
                ..Default::default()
            };
            active.update(conn).await?;
        }
        Ok(())
    }

    pub async fn count_roles_and_permissions(db: &DatabaseConnection) -> Result<(i64, i64), DbErr> {
        let r = roles::Entity::find().count(db).await? as i64;
        let p = permissions::Entity::find().count(db).await? as i64;
        Ok((r, p))
    }

    pub async fn list_role_users(
        db: &DatabaseConnection,
        role_id: Uuid,
    ) -> Result<Vec<users::Model>, DbErr> {
        let binds = user_roles::Entity::find()
            .filter(user_roles::Column::RoleId.eq(role_id))
            .all(db)
            .await?;
        if binds.is_empty() {
            return Ok(vec![]);
        }
        let user_ids: Vec<Uuid> = binds.into_iter().map(|b| b.user_id).collect();
        users::Entity::find()
            .filter(users::Column::Id.is_in(user_ids))
            .order_by_asc(users::Column::Username)
            .all(db)
            .await
    }

    pub async fn replace_role_data_scopes<C: ConnectionTrait>(
        conn: &C,
        role_id: Uuid,
        scopes: &[(String, String)],
    ) -> Result<(), DbErr> {
        role_data_scopes::Entity::delete_many()
            .filter(role_data_scopes::Column::RoleId.eq(role_id))
            .exec(conn)
            .await?;

        let now = Utc::now();
        for (resource_code, scope_type) in scopes {
            let active = role_data_scopes::ActiveModel {
                id: Set(Uuid::new_v4()),
                role_id: Set(role_id),
                resource_code: Set(resource_code.clone()),
                scope_type: Set(scope_type.clone()),
                scope_config: Set(Some(serde_json::json!({}))),
                created_at: Set(now),
                updated_at: Set(now),
            };
            active.insert(conn).await?;
        }
        Ok(())
    }

    pub async fn copy_role_permissions<C: ConnectionTrait>(
        conn: &C,
        source_role_id: Uuid,
        target_role_id: Uuid,
    ) -> Result<usize, DbErr> {
        let rows = role_permissions::Entity::find()
            .filter(role_permissions::Column::RoleId.eq(source_role_id))
            .all(conn)
            .await?;
        let now = Utc::now();
        let count = rows.len();
        for row in rows {
            let active = role_permissions::ActiveModel {
                role_id: Set(target_role_id),
                permission_id: Set(row.permission_id),
                created_at: Set(now),
            };
            active.insert(conn).await?;
        }
        Ok(count)
    }

    pub async fn copy_role_data_scopes<C: ConnectionTrait>(
        conn: &C,
        source_role_id: Uuid,
        target_role_id: Uuid,
    ) -> Result<usize, DbErr> {
        let rows = role_data_scopes::Entity::find()
            .filter(role_data_scopes::Column::RoleId.eq(source_role_id))
            .all(conn)
            .await?;
        let now = Utc::now();
        let count = rows.len();
        for row in rows {
            let active = role_data_scopes::ActiveModel {
                id: Set(Uuid::new_v4()),
                role_id: Set(target_role_id),
                resource_code: Set(row.resource_code),
                scope_type: Set(row.scope_type),
                scope_config: Set(row.scope_config.or_else(|| Some(serde_json::json!({})))),
                created_at: Set(now),
                updated_at: Set(now),
            };
            active.insert(conn).await?;
        }
        Ok(count)
    }

    pub async fn copy_role_menus<C: ConnectionTrait>(
        conn: &C,
        source_role_id: Uuid,
        target_role_id: Uuid,
    ) -> Result<usize, DbErr> {
        let rows = role_menus::Entity::find()
            .filter(role_menus::Column::RoleId.eq(source_role_id))
            .all(conn)
            .await?;
        let now = Utc::now();
        let count = rows.len();
        for row in rows {
            let active = role_menus::ActiveModel {
                role_id: Set(target_role_id),
                menu_id: Set(row.menu_id),
                created_at: Set(now),
            };
            active.insert(conn).await?;
        }
        Ok(count)
    }
}
