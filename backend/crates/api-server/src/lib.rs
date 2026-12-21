//! api-server：NBS HTTP 服务主入口库。
//! 装配路由、CORS、链路追踪 `x-request-id` 中间件与统一应用状态。

use axum::Router;
use axum::extract::Request;
use axum::middleware::{self, Next};
use axum::response::Response;
use http::header::{AUTHORIZATION, CONTENT_TYPE};
use http::{HeaderName, HeaderValue, Method};
use nbs_app_core::AppConfig;
use nbs_common::RequestId;
use nbs_common::request_id::request_id_header_name;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

pub mod bootstrap;
pub mod routes;
pub mod security;
pub mod state;

use state::AppState;

pub fn build_router(state: AppState) -> Router {
    let cors = build_cors_layer(&state.config.cors_allowed_origins);

    Router::new()
        .route("/healthz", axum::routing::get(routes::health::health_check))
        .nest("/api/v1", routes::v1_router())
        .with_state(state)
        .layer(cors)
        .layer(middleware::from_fn(request_id_middleware))
        .layer(TraceLayer::new_for_http())
}

pub fn build_test_router() -> Router {
    let state = AppState::new(
        AppConfig::from_map(&std::collections::HashMap::new()).expect("default config"),
        None,
    );
    build_router(state)
}

fn build_cors_layer(origins: &[String]) -> CorsLayer {
    let parsed: Vec<HeaderValue> = origins
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    CorsLayer::new()
        .allow_origin(AllowOrigin::list(parsed))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            AUTHORIZATION,
            CONTENT_TYPE,
            HeaderName::from_static("x-request-id"),
        ])
        .allow_credentials(true)
}

async fn request_id_middleware(mut req: Request, next: Next) -> Response {
    let header_name = request_id_header_name();
    let req_id = req
        .headers()
        .get(&header_name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty() && v.len() <= 128)
        .map(|v| RequestId(v.to_owned()))
        .unwrap_or_else(RequestId::generate);

    req.extensions_mut().insert(req_id.clone());

    let mut res = next.run(req).await;
    if let Ok(value) = HeaderValue::from_str(req_id.as_str()) {
        res.headers_mut().insert(header_name, value);
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use http::{Request as HttpRequest, StatusCode};
    use tower::ServiceExt;

    #[tokio::test]
    async fn health_endpoint_returns_ok_and_request_id() {
        let app = build_test_router();
        let req = HttpRequest::builder()
            .uri("/api/v1/health")
            .body(Body::empty())
            .expect("build request");

        let resp = app.oneshot(req).await.expect("call router");
        assert_eq!(resp.status(), StatusCode::OK);
        assert!(resp.headers().get("x-request-id").is_some());

        let bytes = axum::body::to_bytes(resp.into_body(), 4096)
            .await
            .expect("read body");
        let json: serde_json::Value = serde_json::from_slice(&bytes).expect("parse json");
        assert_eq!(json["status"], "ok");
        assert_eq!(json["service"], "api-server");
    }

    #[tokio::test]
    async fn propagates_valid_incoming_request_id() {
        let app = build_test_router();
        let req = HttpRequest::builder()
            .uri("/healthz")
            .header("x-request-id", "trace-abc-123")
            .body(Body::empty())
            .expect("build request");

        let resp = app.oneshot(req).await.expect("call router");
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers()
                .get("x-request-id")
                .and_then(|v| v.to_str().ok()),
            Some("trace-abc-123")
        );
    }
}
