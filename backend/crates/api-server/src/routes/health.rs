use axum::Json;
use axum::extract::State;
use chrono::{DateTime, Utc};
use redis::AsyncCommands;
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement};
use serde::Serialize;

use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub version: &'static str,
    pub timestamp: DateTime<Utc>,
    pub database: &'static str,
    pub redis: &'static str,
}

pub async fn health_check(State(state): State<AppState>) -> Json<HealthResponse> {
    let database = match state.db() {
        None => "disabled",
        Some(db) => {
            match db
                .execute(Statement::from_string(
                    DatabaseBackend::Postgres,
                    "SELECT 1".to_owned(),
                ))
                .await
            {
                Ok(_) => "ok",
                Err(_) => "error",
            }
        }
    };

    let redis_status = match state.redis() {
        None => "disabled",
        Some(mut conn) => match conn.get::<_, Option<String>>("__nbs_health_ping__").await {
            Ok(_) => "ok",
            Err(_) => "error",
        },
    };

    let status = if database == "error" || redis_status == "error" {
        "degraded"
    } else {
        "ok"
    };

    Json(HealthResponse {
        status,
        service: "api-server",
        version: env!("CARGO_PKG_VERSION"),
        timestamp: Utc::now(),
        database,
        redis: redis_status,
    })
}
