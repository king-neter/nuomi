use axum::Router;
use axum::routing::get;

pub mod health;

pub fn v1_router() -> Router {
    Router::new().route("/health", get(health::health_check))
}
