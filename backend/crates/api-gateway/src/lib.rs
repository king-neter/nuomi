//! api-gateway：统一 API 网关库。
//! 职责：
//! 1. 唯一对外 HTTP 入口（统一 `POST` 方法、CORS、`x-request-id`）；
//! 2. 全链路接口调用审计（采集操作人、IP、设备信息、脱敏出入参、状态码与耗时）；
//! 3. 按路径前缀反向代理至 4 个下游微服务，并透传 `x-internal-token`；
//! 4. 聚合健康检查（`/healthz`、`/api/v1/health`）。

use api_server::security::{decode_token, load_auth_user_from_db};
use api_server::service_runtime::INTERNAL_TOKEN_HEADER;
use app_core::{AppConfig, AppInfra};
use audit::application::AuditService;
use audit::infrastructure::NewApiAuditLog;
use axum::Json;
use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, Request, State};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use chrono::{DateTime, Utc};
use common::RequestId;
use common::request_id::request_id_header_name;
use http::header::{AUTHORIZATION, CONTENT_TYPE, USER_AGENT};
use http::{HeaderName, HeaderValue, Method, StatusCode};
use redis::AsyncCommands;
use serde::Serialize;
use serde_json::{Map as JsonMap, Value as JsonValue};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;
use uuid::Uuid;

const MAX_BUFFERED_BODY_BYTES: usize = 256 * 1024;
const MAX_LOGGED_BODY_CHARS: usize = 2048;
const MAX_AUDIT_JSON_CHARS: usize = 16 * 1024;

#[derive(Clone)]
pub struct GatewayState {
    pub config: Arc<AppConfig>,
    pub infra: Option<Arc<AppInfra>>,
    pub client: reqwest::Client,
}

impl GatewayState {
    pub fn new(config: AppConfig, infra: Option<AppInfra>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("build reqwest client");
        Self {
            config: Arc::new(config),
            infra: infra.map(Arc::new),
            client,
        }
    }

    pub fn db(&self) -> Option<&sea_orm::DatabaseConnection> {
        self.infra.as_ref().map(|i| &i.db)
    }

    pub fn redis(&self) -> Option<redis::aio::ConnectionManager> {
        self.infra.as_ref().and_then(|i| i.redis.clone())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpstreamService {
    Identity,
    Dict,
    Workflow,
    Business,
}

impl UpstreamService {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Identity => "identity-service",
            Self::Dict => "dict-service",
            Self::Workflow => "workflow-service",
            Self::Business => "business-service",
        }
    }

    pub fn base_url(self, config: &AppConfig) -> &str {
        match self {
            Self::Identity => config.identity_service_url.trim_end_matches('/'),
            Self::Dict => config.dict_service_url.trim_end_matches('/'),
            Self::Workflow => config.workflow_service_url.trim_end_matches('/'),
            Self::Business => config.business_service_url.trim_end_matches('/'),
        }
    }
}

/// 根据 `/api/v1/*` 路径前缀严格映射目标微服务。
pub fn resolve_upstream_service(path: &str) -> Option<UpstreamService> {
    let rel = path.strip_prefix("/api/v1/")?;
    let first = rel.split('/').next().unwrap_or("");
    match first {
        "auth" | "me" | "users" | "roles" | "permissions" | "menus" | "audit-logs" => {
            Some(UpstreamService::Identity)
        }
        "dicts" => Some(UpstreamService::Dict),
        "workflows" => Some(UpstreamService::Workflow),
        "stores" | "dashboard" | "business" | "reports" => Some(UpstreamService::Business),
        _ => None,
    }
}

pub fn build_gateway_router(state: GatewayState) -> Router {
    let cors = build_cors_layer(&state.config.cors_allowed_origins);

    Router::new()
        .route("/healthz", post(gateway_health_check))
        .route("/api/v1/health", post(gateway_health_check))
        .route("/api/v1/{*rest}", post(proxy_to_upstream))
        .with_state(state.clone())
        .layer(cors)
        .layer(middleware::from_fn_with_state(
            state,
            gateway_audit_middleware,
        ))
        .layer(TraceLayer::new_for_http())
}

pub fn build_test_gateway_router() -> Router {
    let cfg = AppConfig::from_map(&HashMap::new()).expect("default config");
    build_gateway_router(GatewayState::new(cfg, None))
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

#[derive(Debug, Serialize)]
struct DownstreamHealth {
    status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    database: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    redis: Option<String>,
}

#[derive(Debug, Serialize)]
struct GatewayHealthResponse {
    status: &'static str,
    service: &'static str,
    version: &'static str,
    timestamp: DateTime<Utc>,
    database: &'static str,
    redis: &'static str,
    services: HashMap<&'static str, DownstreamHealth>,
}

async fn probe_downstream(
    client: &reqwest::Client,
    url: &str,
    internal_token: Option<&str>,
) -> DownstreamHealth {
    let target = format!("{}/api/v1/health", url.trim_end_matches('/'));
    let mut req = client.post(&target).timeout(Duration::from_secs(3));
    if let Some(tok) = internal_token {
        req = req.header(INTERNAL_TOKEN_HEADER, tok);
    }
    match req.send().await {
        Ok(resp) if resp.status().is_success() => {
            if let Ok(json) = resp.json::<JsonValue>().await {
                DownstreamHealth {
                    status: json
                        .get("status")
                        .and_then(|v| v.as_str())
                        .unwrap_or("ok")
                        .to_owned(),
                    database: json
                        .get("database")
                        .and_then(|v| v.as_str())
                        .map(ToOwned::to_owned),
                    redis: json
                        .get("redis")
                        .and_then(|v| v.as_str())
                        .map(ToOwned::to_owned),
                }
            } else {
                DownstreamHealth {
                    status: "ok".to_owned(),
                    database: None,
                    redis: None,
                }
            }
        }
        Ok(_) | Err(_) => DownstreamHealth {
            status: "unreachable".to_owned(),
            database: None,
            redis: None,
        },
    }
}

async fn gateway_health_check(State(state): State<GatewayState>) -> Json<GatewayHealthResponse> {
    let database = match state.db() {
        None => "disabled",
        Some(db) => match db.ping().await {
            Ok(()) => "ok",
            Err(_) => "error",
        },
    };
    let redis_status = match state.redis() {
        None => "disabled",
        Some(mut conn) => match conn.get::<_, Option<String>>("__health_ping__").await {
            Ok(_) => "ok",
            Err(_) => "error",
        },
    };

    let tok = state.config.internal_service_token.as_deref();
    let (h_id, h_dict, h_wf, h_biz) = tokio::join!(
        probe_downstream(&state.client, &state.config.identity_service_url, tok),
        probe_downstream(&state.client, &state.config.dict_service_url, tok),
        probe_downstream(&state.client, &state.config.workflow_service_url, tok),
        probe_downstream(&state.client, &state.config.business_service_url, tok),
    );

    let mut services = HashMap::new();
    let any_down = [&h_id, &h_dict, &h_wf, &h_biz]
        .iter()
        .any(|h| h.status != "ok");
    services.insert(UpstreamService::Identity.name(), h_id);
    services.insert(UpstreamService::Dict.name(), h_dict);
    services.insert(UpstreamService::Workflow.name(), h_wf);
    services.insert(UpstreamService::Business.name(), h_biz);

    let status = if database == "error" || redis_status == "error" || any_down {
        "degraded"
    } else {
        "ok"
    };

    Json(GatewayHealthResponse {
        status,
        service: "api-gateway",
        version: env!("CARGO_PKG_VERSION"),
        timestamp: Utc::now(),
        database,
        redis: redis_status,
        services,
    })
}

async fn proxy_to_upstream(State(state): State<GatewayState>, req: Request) -> Response {
    let req_id = req
        .extensions()
        .get::<RequestId>()
        .map(|r| r.as_str().to_owned())
        .unwrap_or_else(|| RequestId::generate().as_str().to_owned());

    let path = req.uri().path().to_owned();
    let Some(upstream) = resolve_upstream_service(&path) else {
        let body = serde_json::json!({
            "code": "NOT_FOUND",
            "message": format!("未找到路由: {path}"),
            "requestId": req_id,
        });
        return (StatusCode::NOT_FOUND, Json(body)).into_response();
    };

    let target_url = match req.uri().query() {
        Some(q) if !q.is_empty() => format!("{}{path}?{q}", upstream.base_url(&state.config)),
        _ => format!("{}{path}", upstream.base_url(&state.config)),
    };

    let (parts, body) = req.into_parts();
    let body_bytes = match axum::body::to_bytes(body, MAX_BUFFERED_BODY_BYTES).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::PAYLOAD_TOO_LARGE)
                .body(Body::empty())
                .expect("build 413 response");
        }
    };

    let mut builder = state
        .client
        .post(&target_url)
        .header(request_id_header_name().as_str(), &req_id);

    for header in [
        AUTHORIZATION.as_str(),
        CONTENT_TYPE.as_str(),
        USER_AGENT.as_str(),
        "accept",
        "x-client-type",
        "x-device-info",
        "x-forwarded-for",
        "x-real-ip",
    ] {
        if let Some(val) = parts.headers.get(header).and_then(|v| v.to_str().ok()) {
            builder = builder.header(header, val);
        }
    }

    if let Some(secret) = state.config.internal_service_token.as_deref() {
        builder = builder.header(INTERNAL_TOKEN_HEADER, secret);
    }

    if !body_bytes.is_empty() {
        builder = builder.body(body_bytes);
    }

    match builder.send().await {
        Ok(upstream_res) => {
            let status = StatusCode::from_u16(upstream_res.status().as_u16())
                .unwrap_or(StatusCode::BAD_GATEWAY);
            let content_type = upstream_res
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(ToOwned::to_owned);
            match upstream_res.bytes().await {
                Ok(resp_bytes) => {
                    let mut resp_builder = Response::builder().status(status);
                    if let Some(ct) = content_type {
                        resp_builder = resp_builder.header(CONTENT_TYPE, ct);
                    }
                    resp_builder
                        .body(Body::from(resp_bytes))
                        .expect("build proxy response")
                }
                Err(err) => {
                    tracing::error!(error = %err, upstream = upstream.name(), request_id = %req_id, "failed reading upstream response");
                    let body = serde_json::json!({
                        "code": "BAD_GATEWAY",
                        "message": "下游服务响应异常",
                        "requestId": req_id,
                    });
                    (StatusCode::BAD_GATEWAY, Json(body)).into_response()
                }
            }
        }
        Err(err) => {
            tracing::error!(error = %err, upstream = upstream.name(), request_id = %req_id, "upstream service unreachable");
            let body = serde_json::json!({
                "code": "BAD_GATEWAY",
                "message": format!("服务暂不可用（{}）", upstream.name()),
                "requestId": req_id,
            });
            (StatusCode::BAD_GATEWAY, Json(body)).into_response()
        }
    }
}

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

fn derive_action_and_resource(path: &str) -> (String, String) {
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
            if Uuid::parse_str(s).is_ok() {
                "ID".to_owned()
            } else {
                s.to_ascii_uppercase().replace('-', "_")
            }
        })
        .collect();
    let action = format!("GW_POST_{}", action_segments.join("_"))
        .chars()
        .take(100)
        .collect();
    (action, resource_type)
}

fn should_audit_path(method: &Method, path: &str) -> bool {
    *method != Method::OPTIONS
        && path != "/healthz"
        && path != "/api/v1/health"
        && path.starts_with("/api/v1/")
}

async fn gateway_audit_middleware(
    State(state): State<GatewayState>,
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
    let auth_header = req
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(ToOwned::to_owned);

    let is_json = req
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_ascii_lowercase().contains("application/json"))
        .unwrap_or(false);

    let (logged_body, request_body_json, login_username) = if is_json && method == Method::POST {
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
            Err(_) => return api_server::service_runtime::json_payload_too_large(),
        }
    } else {
        (None, None, None)
    };

    req.extensions_mut().insert(req_id.clone());

    let mut res = next.run(req).await;
    let status = res.status().as_u16();
    let latency_ms = start.elapsed().as_millis();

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
        let upstream_name = resolve_upstream_service(&path)
            .map(UpstreamService::name)
            .unwrap_or("gateway");
        if let Some(body_str) = logged_body {
            tracing::info!(
                request_id = %req_id.as_str(),
                upstream = upstream_name,
                client_type = %client_type,
                %method,
                %path,
                %query,
                status,
                latency_ms,
                body = %body_str,
                "gateway request"
            );
        } else {
            tracing::info!(
                request_id = %req_id.as_str(),
                upstream = upstream_name,
                client_type = %client_type,
                %method,
                %path,
                %query,
                status,
                latency_ms,
                "gateway request"
            );
        }
    }

    if do_audit && let Some(db) = state.db().cloned() {
        let cfg = state.config.clone();
        let redis_opt = state.redis();
        let req_id_str = req_id.as_str().to_owned();
        let (action, resource_type) = derive_action_and_resource(&path);
        let query_json = parse_query_map(&query);
        let request_params = match (query_json, request_body_json) {
            (Some(q), Some(b)) => Some(serde_json::json!({ "query": q, "body": b })),
            (Some(q), None) => Some(q),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        let method_str = method.as_str().to_owned();
        tokio::spawn(async move {
            let mut actor_user_id = None;
            let mut actor_username = login_username;
            let mut actor_role = None;

            if let Some(secret) = cfg.jwt_access_secret.as_deref()
                && let Some(raw_auth) = auth_header.as_deref()
                && let Some(token) = raw_auth
                    .strip_prefix("Bearer ")
                    .or_else(|| raw_auth.strip_prefix("bearer "))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                && let Ok(claims) = decode_token(secret, token, "access", Some(req_id_str.clone()))
                && let Ok(uid) = Uuid::parse_str(&claims.sub)
            {
                actor_user_id = Some(uid);
                if let Ok((user, _)) =
                    load_auth_user_from_db(&db, redis_opt, uid, Some(req_id_str.clone())).await
                {
                    actor_username = Some(user.username);
                    if !user.role_codes.is_empty() {
                        actor_role = Some(user.role_codes.join(","));
                    }
                }
            }

            let entry = NewApiAuditLog {
                actor_user_id,
                actor_username,
                actor_role,
                action,
                resource_type,
                resource_id: None,
                request_id: Some(req_id_str),
                client_type,
                http_method: method_str,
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
    use http::{Request as HttpRequest, StatusCode};
    use tower::ServiceExt;

    #[test]
    fn routes_prefixes_to_expected_microservices() {
        assert_eq!(
            resolve_upstream_service("/api/v1/auth/login"),
            Some(UpstreamService::Identity)
        );
        assert_eq!(
            resolve_upstream_service("/api/v1/users/list"),
            Some(UpstreamService::Identity)
        );
        assert_eq!(
            resolve_upstream_service("/api/v1/audit-logs"),
            Some(UpstreamService::Identity)
        );
        assert_eq!(
            resolve_upstream_service("/api/v1/dicts/types/list"),
            Some(UpstreamService::Dict)
        );
        assert_eq!(
            resolve_upstream_service("/api/v1/workflows/tasks/pending"),
            Some(UpstreamService::Workflow)
        );
        assert_eq!(
            resolve_upstream_service("/api/v1/business/dailies/list"),
            Some(UpstreamService::Business)
        );
        assert_eq!(
            resolve_upstream_service("/api/v1/reports/monthly"),
            Some(UpstreamService::Business)
        );
        assert_eq!(resolve_upstream_service("/api/v1/unknown/foo"), None);
    }

    #[tokio::test]
    async fn gateway_health_returns_aggregated_services() {
        let app = build_test_gateway_router();
        let req = HttpRequest::builder()
            .method(Method::POST)
            .uri("/api/v1/health")
            .header("x-request-id", "gw-health-1")
            .body(Body::empty())
            .expect("build request");

        let resp = app.oneshot(req).await.expect("call gateway");
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers()
                .get("x-request-id")
                .and_then(|v| v.to_str().ok()),
            Some("gw-health-1")
        );

        let bytes = axum::body::to_bytes(resp.into_body(), 8192)
            .await
            .expect("read body");
        let json: JsonValue = serde_json::from_slice(&bytes).expect("parse json");
        assert_eq!(json["service"], "api-gateway");
        assert!(json["services"]["identity-service"].is_object());
        assert!(json["services"]["dict-service"].is_object());
        assert!(json["services"]["workflow-service"].is_object());
        assert!(json["services"]["business-service"].is_object());
    }

    #[test]
    fn redacts_secrets_in_gateway_logs() {
        let raw =
            r#"{"username":"sadmin","password":"pw","nested":{"accessToken":"tok","ok":true}}"#;
        let out = format_logged_json_body(raw.as_bytes());
        assert!(!out.contains("\"pw\""));
        assert!(!out.contains("\"tok\""));
        assert!(out.contains("sadmin"));
        assert!(out.contains("[REDACTED]"));
    }
}
