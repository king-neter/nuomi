use nbs_app_core::AppConfig;
use sea_orm::{
    ConnectionTrait, DatabaseBackend, DatabaseConnection, Statement, TransactionTrait, Value,
};
use uuid::Uuid;

use crate::security::hash_password;

/// 受控引导管理员账户：仅当环境变量同时提供用户名与密码，且该用户名不存在时创建并绑定 SUPER_ADMIN。
/// 不会在代码或日志中硬编码/打印任何密码。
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

    let existing = db
        .query_one(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT id FROM users WHERE username = $1",
            vec![Value::String(Some(Box::new(username.to_owned())))],
        ))
        .await;

    if let Ok(Some(_)) = existing {
        return;
    }

    let Ok(password_hash) = hash_password(password) else {
        tracing::error!("failed to hash bootstrap admin password");
        return;
    };

    let Ok(txn) = db.begin().await else {
        tracing::error!("failed to begin bootstrap admin transaction");
        return;
    };

    let role_row = txn
        .query_one(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT id FROM roles WHERE role_code = 'SUPER_ADMIN'",
            vec![],
        ))
        .await;

    let Ok(Some(role_row)) = role_row else {
        tracing::warn!("SUPER_ADMIN role not found, run database seed first");
        return;
    };
    let Ok(role_id) = role_row.try_get::<Uuid>("", "id") else {
        return;
    };

    let user_id = Uuid::new_v4();
    let inserted = txn
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO users (id, username, password_hash, real_name, status) \
             VALUES ($1, $2, $3, $4, 'ACTIVE') ON CONFLICT (username) DO NOTHING",
            vec![
                Value::Uuid(Some(Box::new(user_id))),
                Value::String(Some(Box::new(username.to_owned()))),
                Value::String(Some(Box::new(password_hash))),
                Value::String(Some(Box::new(config.bootstrap_admin_real_name.clone()))),
            ],
        ))
        .await;

    if inserted.is_err() {
        let _ = txn.rollback().await;
        return;
    }

    let bind = txn
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO user_roles (user_id, role_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            vec![
                Value::Uuid(Some(Box::new(user_id))),
                Value::Uuid(Some(Box::new(role_id))),
            ],
        ))
        .await;

    if bind.is_err() {
        let _ = txn.rollback().await;
        return;
    }

    if txn.commit().await.is_ok() {
        tracing::info!(username = %username, "bootstrap SUPER_ADMIN account created");
    }
}
