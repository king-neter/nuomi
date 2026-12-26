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

fn pick_json_str<'a>(value: Option<&'a JsonValue>, keys: &[&str]) -> Option<&'a str> {
    let root = value?;
    // 兼容 { query: ..., body: ... } 复合入参结构
    let candidate = root.get("body").unwrap_or(root);
    for key in keys {
        if let Some(s) = candidate.get(*key).and_then(|v| v.as_str()) {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    None
}

fn format_with_id(prefix: &str, id: Option<&str>, suffix: &str) -> String {
    match id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(val) => format!("{prefix}（{val}）{suffix}"),
        None => format!("{prefix}{suffix}"),
    }
}

fn truncate_chars(text: String, max_len: usize) -> String {
    text.chars().take(max_len).collect()
}

fn derive_action_and_resource(
    method: &Method,
    path: &str,
    request_params: Option<&JsonValue>,
    response_body: Option<&JsonValue>,
    actor_username: Option<&str>,
) -> (String, String, Option<String>) {
    let trimmed = path
        .strip_prefix("/api/v1/")
        .unwrap_or(path.trim_start_matches('/'));
    let segments: Vec<&str> = trimmed.split('/').filter(|s| !s.is_empty()).collect();
    let resource_type = truncate_chars(segments.first().copied().unwrap_or("api").to_owned(), 64);

    let resp_id = pick_json_str(response_body, &["id"]);
    let actor = actor_username.map(str::trim).filter(|s| !s.is_empty());

    let (desc, resource_id): (String, Option<&str>) = match segments.as_slice() {
        // Auth & current user
        ["auth", "login"] => {
            let user = pick_json_str(request_params, &["username"]).or(actor);
            (format_with_id("账号登录", user, ""), user)
        }
        ["auth", "refresh"] => ("刷新登录令牌".to_owned(), None),
        ["auth", "logout"] => (format_with_id("账号登出", actor, ""), actor),
        ["auth", "me"] => (format_with_id("查询当前用户信息", actor, ""), actor),
        ["auth", "me", "permissions"] => (format_with_id("查询当前用户权限", actor, ""), actor),
        ["me", "menus"] => (format_with_id("查询当前用户菜单", actor, ""), actor),

        // Users
        ["users", "list"] => ("查询用户列表".to_owned(), None),
        ["users", "create"] => {
            let id = resp_id.or_else(|| pick_json_str(request_params, &["username"]));
            (format_with_id("新增用户", id, "数据"), id)
        }
        ["users", id, "update"] => (format_with_id("修改用户", Some(id), "数据"), Some(id)),
        ["users", id, "status"] => (format_with_id("变更用户", Some(id), "状态数据"), Some(id)),
        ["users", id, "roles"] => (format_with_id("分配用户", Some(id), "角色数据"), Some(id)),

        // Roles & permissions
        ["roles", "list"] => ("查询角色列表".to_owned(), None),
        ["roles", "create"] => {
            let id = resp_id.or_else(|| pick_json_str(request_params, &["roleCode"]));
            (format_with_id("新增角色", id, "数据"), id)
        }
        ["roles", id, "update"] => (format_with_id("修改角色", Some(id), "数据"), Some(id)),
        ["roles", id, "delete"] => (format_with_id("删除角色", Some(id), "数据"), Some(id)),
        ["roles", id, "copy"] => (format_with_id("复制角色", Some(id), "数据"), Some(id)),
        ["roles", id, "users"] => (format_with_id("查询角色", Some(id), "成员列表"), Some(id)),
        ["roles", id, "data-scopes", "get"] => {
            (format_with_id("查询角色", Some(id), "数据范围"), Some(id))
        }
        ["roles", id, "data-scopes", "set"] => {
            (format_with_id("设置角色", Some(id), "数据范围"), Some(id))
        }
        ["roles", id, "menus", "get"] => {
            (format_with_id("查询角色", Some(id), "菜单配置"), Some(id))
        }
        ["roles", id, "menus", "set"] => {
            (format_with_id("设置角色", Some(id), "菜单配置"), Some(id))
        }
        ["roles", id, "permissions", "get"] => {
            (format_with_id("查询角色", Some(id), "权限配置"), Some(id))
        }
        ["roles", id, "permissions", "set"] => {
            (format_with_id("设置角色", Some(id), "权限配置"), Some(id))
        }
        ["permissions"] => ("查询权限列表".to_owned(), None),

        // Menus
        ["menus", "list"] => ("查询菜单列表".to_owned(), None),
        ["menus", "create"] => {
            let id = resp_id.or_else(|| pick_json_str(request_params, &["menuCode"]));
            (format_with_id("新增菜单", id, "数据"), id)
        }
        ["menus", "sort"] => ("调整菜单排序数据".to_owned(), None),
        ["menus", id, "update"] => (format_with_id("修改菜单", Some(id), "数据"), Some(id)),
        ["menus", id, "delete"] => (format_with_id("删除菜单", Some(id), "数据"), Some(id)),
        ["menus", id, "status"] => (format_with_id("变更菜单", Some(id), "状态数据"), Some(id)),

        // Audit logs
        ["audit-logs"] => ("查询审计日志列表".to_owned(), None),

        // Dicts
        ["dicts", "types", "list"] => ("查询字典类型列表".to_owned(), None),
        ["dicts", "types", "create"] => {
            let id = resp_id.or_else(|| pick_json_str(request_params, &["dictCode"]));
            (format_with_id("新增字典类型", id, "数据"), id)
        }
        ["dicts", "types", id, "update"] => {
            (format_with_id("修改字典类型", Some(id), "数据"), Some(id))
        }
        ["dicts", "types", id, "delete"] => {
            (format_with_id("删除字典类型", Some(id), "数据"), Some(id))
        }
        ["dicts", "types", id, "items", "list"] => (
            format_with_id("查询字典类型", Some(id), "字典项列表"),
            Some(id),
        ),
        ["dicts", "types", type_id, "items", "create"] => {
            let id = resp_id
                .or_else(|| pick_json_str(request_params, &["itemValue"]))
                .or(Some(type_id));
            (format_with_id("新增字典项", id, "数据"), id)
        }
        ["dicts", "items", item_id, "update"] => (
            format_with_id("修改字典项", Some(item_id), "数据"),
            Some(item_id),
        ),
        ["dicts", "items", item_id, "delete"] => (
            format_with_id("删除字典项", Some(item_id), "数据"),
            Some(item_id),
        ),
        ["dicts", "data", dict_code] => (
            format_with_id("查询字典", Some(dict_code), "数据"),
            Some(dict_code),
        ),

        // Workflows
        ["workflows", "definitions", "list"] => ("查询审批流程定义列表".to_owned(), None),
        ["workflows", "definitions", "create"] => {
            let id = resp_id.or_else(|| pick_json_str(request_params, &["workflowCode"]));
            (format_with_id("新增审批流程定义", id, "数据"), id)
        }
        ["workflows", "definitions", id, "update"] => (
            format_with_id("修改审批流程定义", Some(id), "数据"),
            Some(id),
        ),
        ["workflows", "tasks", "pending"] => ("查询待办审批任务列表".to_owned(), None),
        ["workflows", "tasks", "done"] => ("查询已办审批任务列表".to_owned(), None),
        ["workflows", "tasks", id, "approve"] => {
            (format_with_id("审批通过任务", Some(id), "数据"), Some(id))
        }
        ["workflows", "tasks", id, "reject"] => {
            (format_with_id("审批驳回任务", Some(id), "数据"), Some(id))
        }
        ["workflows", "instances"] => ("查询审批流程实例列表".to_owned(), None),

        // Stores, dashboard, dailies, corrections, reports
        ["stores"] => ("查询门店列表".to_owned(), None),
        ["dashboard", "summary"] => ("查询工作台概览数据".to_owned(), None),
        ["business", "dailies", "list"] => ("查询营业日报列表".to_owned(), None),
        ["business", "dailies", "export"] => ("导出营业日报 Excel".to_owned(), None),
        ["business", "dailies", "create"] => {
            let id = resp_id.or_else(|| pick_json_str(request_params, &["businessDate"]));
            (format_with_id("新增营业日报", id, "数据"), id)
        }
        ["business", "dailies", id, "detail"] => {
            (format_with_id("查询营业日报", Some(id), "详情"), Some(id))
        }
        ["business", "dailies", id, "update"] => {
            (format_with_id("修改营业日报", Some(id), "数据"), Some(id))
        }
        ["business", "dailies", id, "submit"] => {
            (format_with_id("提交营业日报", Some(id), "审核"), Some(id))
        }
        ["business", "dailies", id, "withdraw"] => {
            (format_with_id("撤回营业日报", Some(id), "审核"), Some(id))
        }
        ["business", "dailies", id, "approve"] => (
            format_with_id("审核通过营业日报", Some(id), "数据"),
            Some(id),
        ),
        ["business", "dailies", id, "reject"] => (
            format_with_id("审核驳回营业日报", Some(id), "数据"),
            Some(id),
        ),
        ["business", "dailies", id, "lock"] => {
            (format_with_id("锁定营业日报", Some(id), "数据"), Some(id))
        }
        ["business", "dailies", id, "unlock"] => {
            (format_with_id("解锁营业日报", Some(id), "数据"), Some(id))
        }
        ["business", "dailies", daily_id, "corrections"] => {
            let id = resp_id.or(Some(daily_id));
            (format_with_id("提交日报更正申请", id, "数据"), id)
        }
        ["business", "dailies", id, "reviews"] => (
            format_with_id("查询营业日报", Some(id), "审核历史"),
            Some(id),
        ),
        ["business", "corrections"] => ("查询日报更正申请列表".to_owned(), None),
        ["business", "corrections", id, "approve"] => (
            format_with_id("通过日报更正申请", Some(id), "数据"),
            Some(id),
        ),
        ["business", "corrections", id, "reject"] => (
            format_with_id("驳回日报更正申请", Some(id), "数据"),
            Some(id),
        ),
        ["reports", "monthly"] => ("查询经营月报数据".to_owned(), None),
        ["reports", "overview"] => ("查询经营概览报表数据".to_owned(), None),
        ["reports", "trends"] => ("查询经营趋势报表数据".to_owned(), None),

        // Fallback for unknown endpoints
        _ => {
            let path_id = segments
                .iter()
                .rev()
                .find(|s| uuid::Uuid::parse_str(s).is_ok())
                .copied();
            let desc = format_with_id(
                &format!("调用接口 {} {}", method.as_str(), trimmed),
                path_id.or(resp_id),
                "",
            );
            (desc, path_id.or(resp_id))
        }
    };

    (
        truncate_chars(desc, 100),
        resource_type,
        resource_id.map(|s| truncate_chars(s.to_owned(), 128)),
    )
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
        let actor_username = actor
            .as_ref()
            .map(|a| a.username.clone())
            .or(login_username);
        let query_json = parse_query_map(&query);
        let request_params = match (query_json, request_body_json) {
            (Some(q), Some(b)) => Some(serde_json::json!({ "query": q, "body": b })),
            (Some(q), None) => Some(q),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        let (action, resource_type, resource_id) = derive_action_and_resource(
            &method,
            &path,
            request_params.as_ref(),
            response_body_json.as_ref(),
            actor_username.as_deref(),
        );
        let entry = NewApiAuditLog {
            actor_user_id: actor.as_ref().map(|a| a.user_id),
            actor_username,
            actor_role: actor.as_ref().and_then(|a| {
                if a.role_codes.is_empty() {
                    None
                } else {
                    Some(a.role_codes.join(","))
                }
            }),
            action,
            resource_type,
            resource_id,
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
    fn derives_detailed_action_and_resource_id() {
        let (action, resource, resource_id) = derive_action_and_resource(
            &Method::POST,
            "/api/v1/workflows/tasks/550e8400-e29b-41d4-a716-446655440000/approve",
            None,
            None,
            Some("sadmin"),
        );
        assert_eq!(resource, "workflows");
        assert_eq!(
            resource_id.as_deref(),
            Some("550e8400-e29b-41d4-a716-446655440000")
        );
        assert_eq!(
            action,
            "审批通过任务（550e8400-e29b-41d4-a716-446655440000）数据"
        );

        let created = serde_json::json!({ "id": "660e8400-e29b-41d4-a716-446655440001" });
        let (create_action, create_resource, create_id) = derive_action_and_resource(
            &Method::POST,
            "/api/v1/users/create",
            None,
            Some(&created),
            Some("sadmin"),
        );
        assert_eq!(create_resource, "users");
        assert_eq!(
            create_id.as_deref(),
            Some("660e8400-e29b-41d4-a716-446655440001")
        );
        assert_eq!(
            create_action,
            "新增用户（660e8400-e29b-41d4-a716-446655440001）数据"
        );

        let (dict_action, dict_resource, dict_id) = derive_action_and_resource(
            &Method::POST,
            "/api/v1/dicts/data/daily_status",
            None,
            None,
            Some("sadmin"),
        );
        assert_eq!(dict_resource, "dicts");
        assert_eq!(dict_id.as_deref(), Some("daily_status"));
        assert_eq!(dict_action, "查询字典（daily_status）数据");
    }
}
