use nbs_app_core::AppConfig;
use nbs_app_core::entities::{roles, user_roles, users};
use nbs_app_core::password::hash_password;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set,
    TransactionTrait,
};
use uuid::Uuid;

/// 受控引导管理员账户：仅当环境变量同时提供用户名与密码，且该用户名不存在时创建并绑定 SUPER_ADMIN。
pub async fn ensure_bootstrap_admin(db: &DatabaseConnection, config: &AppConfig) {
    let (Some(username), Some(password)) = (
        config.bootstrap_admin_user.as_deref(),
        config.bootstrap_admin_password.as_deref(),
    ) else {
        return;
    };
    if password.len() < 8 {
        tracing::warn!("NBS_BOOTSTRAP_ADMIN_PASSWORD length < 8, skipping bootstrap admin");
        return;
    }

    let exists = users::Entity::find()
        .filter(users::Column::Username.eq(username))
        .one(db)
        .await;
    if let Ok(Some(_)) = exists {
        return;
    }

    let Ok(password_hash) = hash_password(password) else {
        tracing::error!("failed to hash bootstrap admin password");
        return;
    };
    let Ok(txn) = db.begin().await else {
        return;
    };
    let Ok(Some(sa_role)) = roles::Entity::find()
        .filter(roles::Column::RoleCode.eq("SUPER_ADMIN"))
        .one(&txn)
        .await
    else {
        return;
    };

    let now = chrono::Utc::now();
    let user_id = Uuid::new_v4();
    let new_user = users::ActiveModel {
        id: Set(user_id),
        username: Set(username.to_owned()),
        password_hash: Set(Some(password_hash)),
        real_name: Set(Some(config.bootstrap_admin_real_name.clone())),
        phone: Set(None),
        status: Set("ACTIVE".to_owned()),
        permission_version: Set(1),
        failed_login_count: Set(0),
        locked_until: Set(None),
        last_login_at: Set(None),
        created_at: Set(now),
        updated_at: Set(now),
    };
    if new_user.insert(&txn).await.is_err() {
        let _ = txn.rollback().await;
        return;
    }

    let bind = user_roles::ActiveModel {
        user_id: Set(user_id),
        role_id: Set(sa_role.id),
        assigned_by: Set(None),
        created_at: Set(now),
    };
    if bind.insert(&txn).await.is_err() {
        let _ = txn.rollback().await;
        return;
    }
    if txn.commit().await.is_ok() {
        tracing::info!(username = %username, "bootstrap SUPER_ADMIN account created");
    }
}
