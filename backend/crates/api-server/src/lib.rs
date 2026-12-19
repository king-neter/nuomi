use axum::Router;
use axum::extract::Request;
use axum::middleware::{self, Next};
use axum::response::Response;
use http::HeaderValue;
use nbs_common::RequestId;
use nbs_common::request_id::request_id_header_name;
use tower_http::trace::TraceLayer;

pub mod routes;

pub fn build_router() -> Router {
    Router::new()
        .route("/healthz", axum::routing::get(routes::health::health_check))
        .nest("/api/v1", routes::v1_router())
        .layer(middleware::from_fn(request_id_middleware))
        .layer(TraceLayer::new_for_http())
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
        let app = build_router();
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
        let app = build_router();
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
