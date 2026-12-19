use nbs_app_core::{AppConfig, AppInfra};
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

    pub fn redis(&self) -> Option<redis::aio::ConnectionManager> {
        self.infra.as_ref().and_then(|i| i.redis.clone())
    }
}
