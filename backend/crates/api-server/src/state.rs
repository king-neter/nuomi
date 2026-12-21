//! 全局共享应用状态（注入配置、数据库连接池与 Redis 连接）。

use nbs_app_core::{AppConfig, AppInfra};
use nbs_common::AppError;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub infra: Option<AppInfra>,
}

impl AppState {
    pub fn new(config: AppConfig, infra: Option<AppInfra>) -> Self {
        Self {
            config: Arc::new(config),
            infra,
        }
    }

    pub fn db(&self) -> Option<&sea_orm::DatabaseConnection> {
        self.infra.as_ref().map(|i| &i.db)
    }

    pub fn require_db(
        &self,
        request_id: Option<String>,
    ) -> Result<&sea_orm::DatabaseConnection, AppError> {
        self.db().ok_or(AppError::Internal { request_id })
    }

    pub fn redis(&self) -> Option<redis::aio::ConnectionManager> {
        self.infra.as_ref().and_then(|i| i.redis.clone())
    }
}
