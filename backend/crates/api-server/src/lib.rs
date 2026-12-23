//! api-server：HTTP 服务主入口库。
//! 装配路由、CORS、链路追踪 `x-request-id` 与全链路接口调用审计中间件。

use app_core::AppConfig;
use audit::application::AuditService;
use audit::infrastructure::NewApiAuditLog;
use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, Request, State};
use axum::middleware::{self, Next};
use axum::response::Response;
use common::RequestId;
use common::request_id::request_id_header_name;
use http::header::{AUTHORIZATION, CONTENT_TYPE, USER_AGENT};
use http::{HeaderName, HeaderValue, Method};
use serde_json::{Map as JsonMap, Value as JsonValue};
use std::net::SocketAddr;
use std::time::Instant;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

const MAX_BUFFERED_BODY_BYTES: usize = 256 * 1024;
const MAX_LOGGED_BODY_CHARS: usize = 2048;
const MAX_AUDIT_JSON_CHARS: usize = 16 * 1024;

pub mod bootstrap;
pub mod routes;
pub mod security;
pub mod service_runtime;
pub mod state;

use security::AuditActorSlot;
use state::AppState;

pub fn build_router(state: AppState) -> Router {
    let cors = build_cors_layer(&state.config.cors_allowed_origins);

    Router::new()
        .route(
            "/healthz",
            axum::routing::post(routes::health::health_check),
        )
        .nest("/api/v1", routes::v1_router())
        .with_state(state.clone())
        .layer(cors)
        .layer(middleware::from_fn_with_state(
            state,
            request_audit_middleware,
        ))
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
        .allow_methods([Method::POST, Method::OPTIONS])
        .allow_headers([
            AUTHORIZATION,
            CONTENT_TYPE,
            HeaderName::from_static("x-request-id"),
            HeaderName::from_static("x-client-type"),
            HeaderName::from_static("x-device-info"),
        ])
        .allow_credentials(true)
}

/// 递归脱敏 JSON 中的敏感字段（密码、令牌、密钥、Cookie 等），严禁写入明文日志或审计表。
fn redact_json_secrets(value: &mut JsonValue) {
    match value {
        JsonValue::Object(map) => {
            for (k, v) in map.iter_mut() {
                let lower = k.to_ascii_lowercase();
                if lower.contains("password")
                    || lower.contains("secret")
                    || lower.contains("token")
                    || lower.contains("authorization")
                    || lower.contains("cookie")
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

fn parse_redacted_audit_json(bytes: &[u8]) -> Option<JsonValue> {
    if bytes.is_empty() {
        return None;
    }
    let mut json = serde_json::from_slice::<JsonValue>(bytes).ok()?;
    redact_json_secrets(&mut json);
    let serialized = json.to_string();
    if serialized.chars().count() > MAX_AUDIT_JSON_CHARS {
        let preview: String = serialized.chars().take(1024).collect();
        return Some(serde_json::json!({
            "_truncated": true,
            "_length": serialized.len(),
            "_preview": preview,
        }));
    }
    Some(json)
}

fn extract_client_type(req: &Request, user_agent: Option<&str>) -> String {
    if let Some(raw) = req
        .headers()
        .get("x-client-type")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim().to_ascii_uppercase())
        && matches!(raw.as_str(), "ADMIN_WEB" | "MINIAPP")
    {
        return raw;
    }
    if let Some(ua) = user_agent {
        let lower = ua.to_ascii_lowercase();
        if lower.contains("micromessenger") || lower.contains("miniprogram") {
            return "MINIAPP".to_owned();
        }
    }
    "UNKNOWN".to_owned()
}

fn extract_client_ip(req: &Request) -> Option<String> {
    if let Some(xff) = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
    {
        let first = xff.split(',').next().map(str::trim).unwrap_or("");
        if !first.is_empty() && first.len() <= 64 {
            return Some(first.to_owned());
        }
    }
    if let Some(real_ip) = req
        .headers()
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 64)
    {
        return Some(real_ip.to_owned());
    }
    req.extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip().to_string())
}

fn decode_percent_encoded(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(10 + b - b'a'),
        b'A'..=b'F' => Some(10 + b - b'A'),
        _ => None,
    }
}

fn extract_device_info(req: &Request) -> Option<JsonValue> {
    let raw = req
        .headers()
        .get("x-device-info")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 2048)?;
    let decoded = if raw.starts_with('%') || raw.contains("%22") {
        decode_percent_encoded(raw)
    } else {
        raw.to_owned()
    };
    if let Ok(mut json) = serde_json::from_str::<JsonValue>(&decoded) {
        redact_json_secrets(&mut json);
        Some(json)
    } else {
        Some(serde_json::json!({ "raw": decoded }))
    }
}

fn parse_query_map(query: &str) -> Option<JsonValue> {
    if query.is_empty() {
        return None;
    }
    let mut map = JsonMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let mut iter = pair.splitn(2, '=');
        let key = decode_percent_encoded(iter.next().unwrap_or(""));
        let val = decode_percent_encoded(iter.next().unwrap_or(""));
        if !key.is_empty() {
            map.insert(key, JsonValue::String(val));
        }
    }
    if map.is_empty() {
        None
    } else {
        let mut json = JsonValue::Object(map);
        redact_json_secrets(&mut json);
        Some(json)
    }
}

fn derive_action_and_resource(method: &Method, path: &str) -> (String, String) {
    let trimmed = path
        .strip_prefix("/api/v1/")
        .unwrap_or(path.trim_start_matches('/'));
    let segments: Vec<&str> = trimmed
        .split('/')
        .filter(|s| !s.is_empty())
        .take(4)
        .collect();
    let resource_type = segments
        .first()
        .copied()
        .unwrap_or("api")
        .chars()
        .take(64)
        .collect::<String>();
    let action_segments: Vec<String> = segments
        .iter()
        .map(|s| {
            if uuid::Uuid::parse_str(s).is_ok() {
                "ID".to_owned()
            } else {
                s.to_ascii_uppercase().replace('-', "_")
            }
        })
        .collect();
    let action = format!("API_{}_{}", method.as_str(), action_segments.join("_"))
        .chars()
        .take(100)
        .collect();
    (action, resource_type)
}

fn should_audit_path(method: &Method, path: &str) -> bool {
    if *method == Method::OPTIONS {
        return false;
    }
    if path == "/healthz" || path == "/api/v1/health" {
        return false;
    }
    path.starts_with("/api/v1/")
}

async fn request_audit_middleware(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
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
    let do_audit = should_audit_path(&method, &path);

    let user_agent = req
        .headers()
        .get(USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.chars().take(512).collect::<String>());
    let client_type = extract_client_type(&req, user_agent.as_deref());
    let ip_address = extract_client_ip(&req);
    let device_info = extract_device_info(&req);

    let is_json = req
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_ascii_lowercase().contains("application/json"))
        .unwrap_or(false);

    let (logged_body, request_body_json, login_username) =
        if is_json && matches!(method, Method::POST | Method::PUT | Method::DELETE) {
            let (parts, body) = req.into_parts();
            match axum::body::to_bytes(body, MAX_BUFFERED_BODY_BYTES).await {
                Ok(bytes) => {
                    let formatted = format_logged_json_body(&bytes);
                    let audit_json = if do_audit {
                        parse_redacted_audit_json(&bytes)
                    } else {
                        None
                    };
                    let login_user = if path == "/api/v1/auth/login" {
                        audit_json
                            .as_ref()
                            .and_then(|v| v.get("username"))
                            .and_then(|v| v.as_str())
                            .map(ToOwned::to_owned)
                    } else {
                        None
                    };
                    req = Request::from_parts(parts, Body::from(bytes));
                    (Some(formatted), audit_json, login_user)
                }
                Err(_) => {
                    return Response::builder()
                        .status(http::StatusCode::PAYLOAD_TOO_LARGE)
                        .body(Body::empty())
                        .expect("build 413 response");
                }
            }
        } else {
            (None, None, None)
        };

    let actor_slot = AuditActorSlot::default();
    req.extensions_mut().insert(req_id.clone());
    req.extensions_mut().insert(actor_slot.clone());

    let mut res = next.run(req).await;
    let status = res.status().as_u16();
    let latency_ms = start.elapsed().as_millis();

    // 捕获 JSON 响应体用于接口审计（跳过 /audit-logs 列表本身，避免日志滚雪球膨胀）
    let response_body_json = if do_audit && path != "/api/v1/audit-logs" {
        let is_resp_json = res
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.to_ascii_lowercase().contains("application/json"))
            .unwrap_or(false);
        if is_resp_json {
            let (parts, body) = res.into_parts();
            match axum::body::to_bytes(body, MAX_BUFFERED_BODY_BYTES).await {
                Ok(bytes) => {
                    let parsed = parse_redacted_audit_json(&bytes);
                    res = Response::from_parts(parts, Body::from(bytes));
                    parsed
                }
                Err(_) => {
                    res = Response::from_parts(parts, Body::empty());
                    Some(serde_json::json!({ "_truncated": true, "_reason": "response_too_large" }))
                }
            }
        } else {
            None
        }
    } else {
        None
    };

    if method != Method::OPTIONS {
        if let Some(body_str) = logged_body {
            tracing::info!(
                request_id = %req_id.as_str(),
                client_type = %client_type,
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
                client_type = %client_type,
                %method,
                %path,
                %query,
                status,
                latency_ms,
                "http request"
            );
        }
    }

    if do_audit && let Some(db) = state.db().cloned() {
        let actor = actor_slot.0.lock().ok().and_then(|g| g.clone());
        let (action, resource_type) = derive_action_and_resource(&method, &path);
        let query_json = parse_query_map(&query);
        let request_params = match (query_json, request_body_json) {
            (Some(q), Some(b)) => Some(serde_json::json!({ "query": q, "body": b })),
            (Some(q), None) => Some(q),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        let entry = NewApiAuditLog {
            actor_user_id: actor.as_ref().map(|a| a.user_id),
            actor_username: actor
                .as_ref()
                .map(|a| a.username.clone())
                .or(login_username),
            actor_role: actor.as_ref().and_then(|a| {
                if a.role_codes.is_empty() {
                    None
                } else {
                    Some(a.role_codes.join(","))
                }
            }),
            action,
            resource_type,
            resource_id: None,
            request_id: Some(req_id.as_str().to_owned()),
            client_type,
            http_method: method.as_str().to_owned(),
            request_path: path.chars().take(255).collect(),
            request_query: if query.is_empty() { None } else { Some(query) },
            request_params,
            response_status: i32::from(status),
            response_body: response_body_json,
            latency_ms: latency_ms.min(i64::MAX as u128) as i64,
            ip_address,
            user_agent,
            device_info,
        };
        tokio::spawn(async move {
            AuditService::record_api_call(&db, entry).await;
        });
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
            .method(Method::POST)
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
            .method(Method::POST)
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

    #[test]
    fn derives_clean_action_and_resource_from_path() {
        let (action, resource) = derive_action_and_resource(
            &Method::POST,
            "/api/v1/workflows/tasks/550e8400-e29b-41d4-a716-446655440000/approve",
        );
        assert_eq!(resource, "workflows");
        assert_eq!(action, "API_POST_WORKFLOWS_TASKS_ID_APPROVE");
    }
}
