use sea_orm::{ConnectionTrait, DatabaseBackend, Statement, Value};
use serde_json::Value as JsonValue;
use uuid::Uuid;

/// 写入只追加审计日志（audit_logs）；严禁传入密码、Token 或密钥。
#[allow(clippy::too_many_arguments)]
pub async fn write_audit_log<C>(
    conn: &C,
    actor_user_id: Option<Uuid>,
    action: &str,
    resource_type: &str,
    resource_id: Option<&str>,
    request_id: Option<&str>,
    before_data: Option<JsonValue>,
    after_data: Option<JsonValue>,
) where
    C: ConnectionTrait,
{
    let res = conn
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO audit_logs \
             (actor_user_id, action, resource_type, resource_id, request_id, before_data, after_data) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            vec![
                Value::Uuid(actor_user_id.map(Box::new)),
                Value::String(Some(Box::new(action.to_owned()))),
                Value::String(Some(Box::new(resource_type.to_owned()))),
                Value::String(resource_id.map(|s| Box::new(s.to_owned()))),
                Value::String(request_id.map(|s| Box::new(s.to_owned()))),
                Value::Json(before_data.map(Box::new)),
                Value::Json(after_data.map(Box::new)),
            ],
        ))
        .await;

    if let Err(err) = res {
        tracing::error!(error = %err, action, resource_type, "failed to write audit_log");
    }
}
