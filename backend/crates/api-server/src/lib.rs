//! api-server：NBS HTTP 服务主入口库。
//! 装配路由、CORS、链路追踪 `x-request-id` 中间件与统一应用状态。

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::middleware::{self, Next};
use axum::response::Response;
use http::header::{AUTHORIZATION, CONTENT_TYPE};
use http::{HeaderName, HeaderValue, Method};
use nbs_app_core::AppConfig;
use nbs_common::RequestId;
use nbs_common::request_id::request_id_header_name;
use serde_json::Value as JsonValue;
use std::time::Instant;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

const MAX_BUFFERED_BODY_BYTES: usize = 256 * 1024;
const MAX_LOGGED_BODY_CHARS: usize = 2048;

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

/// 递归脱敏 JSON 请求体中的敏感字段（密码、令牌、密钥等），严禁写入明文日志。
fn redact_json_secrets(value: &mut JsonValue) {
    match value {
        JsonValue::Object(map) => {
            for (k, v) in map.iter_mut() {
                let lower = k.to_ascii_lowercase();
                if lower.contains("password")
                    || lower.contains("secret")
                    || lower.contains("token")
                    || lower.contains("authorization")
                {
                    *v = JsonValue::String("[REDACTED]".to_owned());
                } else {
                    redact_json_secrets(v);
                }
            }
        }
        JsonValue::Array(items) => {
            for item in items.iter_mut() {
                redact_json_secrets(item);
            }
        }
        _ => {}
    }
}

fn format_logged_json_body(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    match serde_json::from_slice::<JsonValue>(bytes) {
        Ok(mut json) => {
            redact_json_secrets(&mut json);
            let full = json.to_string();
            if full.chars().count() > MAX_LOGGED_BODY_CHARS {
                let truncated: String = full.chars().take(MAX_LOGGED_BODY_CHARS).collect();
                format!("{truncated}...[TRUNCATED]")
            } else {
                full
            }
        }
        Err(_) => "[non-json body]".to_owned(),
    }
}

async fn request_id_middleware(mut req: Request, next: Next) -> Response {
    let start = Instant::now();
    let header_name = request_id_header_name();
    let req_id = req
        .headers()
        .get(&header_name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty() && v.len() <= 128)
        .map(|v| RequestId(v.to_owned()))
        .unwrap_or_else(RequestId::generate);

    let method = req.method().clone();
    let path = req.uri().path().to_owned();
    let query = req.uri().query().unwrap_or("").to_owned();

    // 对 JSON 写入请求记录脱敏后的请求体，方便联调定位参数问题
    let is_json = req
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_ascii_lowercase().contains("application/json"))
        .unwrap_or(false);
    let logged_body = if is_json && matches!(method, Method::POST | Method::PUT) {
        let (parts, body) = req.into_parts();
        match axum::body::to_bytes(body, MAX_BUFFERED_BODY_BYTES).await {
            Ok(bytes) => {
                let formatted = format_logged_json_body(&bytes);
                req = Request::from_parts(parts, Body::from(bytes));
                Some(formatted)
            }
            Err(_) => {
                return Response::builder()
                    .status(http::StatusCode::PAYLOAD_TOO_LARGE)
                    .body(Body::empty())
                    .expect("build 413 response");
            }
        }
    } else {
        None
    };

    req.extensions_mut().insert(req_id.clone());

    let mut res = next.run(req).await;
    let status = res.status().as_u16();
    let latency_ms = start.elapsed().as_millis();

    if method != Method::OPTIONS {
        if let Some(body_str) = logged_body {
            tracing::info!(
                request_id = %req_id.as_str(),
                %method,
                %path,
                %query,
                status,
                latency_ms,
                body = %body_str,
                "http request"
            );
        } else {
            tracing::info!(
                request_id = %req_id.as_str(),
                %method,
                %path,
                %query,
                status,
                latency_ms,
                "http request"
            );
        }
    }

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

    #[test]
    fn redacts_sensitive_fields_in_logged_body() {
        let raw =
            r#"{"username":"sadmin","password":"secret","nested":{"refreshToken":"abc","ok":1}}"#;
        let out = format_logged_json_body(raw.as_bytes());
        assert!(!out.contains("secret"));
        assert!(!out.contains("abc"));
        assert!(out.contains("sadmin"));
        assert!(out.contains("[REDACTED]"));
    }
}
