//! 共享微服务运行时 helper：日志初始化、优雅停机、内部通信密钥校验与健康检查装配。

use app_core::{AppConfig, AppInfra, connect_database, connect_redis};
use axum::Json;
use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use chrono::Utc;
use common::RequestId;
use common::request_id::request_id_header_name;
use http::{HeaderValue, StatusCode};
use redis::AsyncCommands;
use serde::Serialize;
use std::net::SocketAddr;
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, fmt};

use crate::bootstrap::ensure_bootstrap_admin;
use crate::state::AppState;

pub const INTERNAL_TOKEN_HEADER: &str = "x-internal-token";

#[derive(Debug, Serialize)]
struct ServiceHealthResponse {
    status: &'static str,
    service: &'static str,
    version: &'static str,
    timestamp: chrono::DateTime<Utc>,
    database: &'static str,
    redis: &'static str,
}

#[derive(Clone)]
struct HealthState {
    service_name: &'static str,
    app_state: AppState,
}

async fn service_health_check(State(hs): State<HealthState>) -> Json<ServiceHealthResponse> {
    let database = match hs.app_state.db() {
        None => "disabled",
        Some(db) => match db.ping().await {
            Ok(()) => "ok",
            Err(_) => "error",
        },
    };
    let redis_status = match hs.app_state.redis() {
        None => "disabled",
        Some(mut conn) => match conn.get::<_, Option<String>>("__health_ping__").await {
            Ok(_) => "ok",
            Err(_) => "error",
        },
    };
    let status = if database == "error" || redis_status == "error" {
        "degraded"
    } else {
        "ok"
    };

    Json(ServiceHealthResponse {
        status,
        service: hs.service_name,
        version: env!("CARGO_PKG_VERSION"),
        timestamp: Utc::now(),
        database,
        redis: redis_status,
    })
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

async fn internal_token_middleware(
    State(expected): State<Option<String>>,
    mut req: Request,
    next: Next,
) -> Response {
    let header_name = request_id_header_name();
    let req_id = req
        .headers()
        .get(&header_name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty() && v.len() <= 128)
        .map(|v| RequestId(v.to_owned()))
        .unwrap_or_else(RequestId::generate);

    let path = req.uri().path();
    let is_health = path == "/healthz" || path == "/api/v1/health";

    if !is_health && let Some(secret) = expected.as_deref() {
        let provided = req
            .headers()
            .get(INTERNAL_TOKEN_HEADER)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if !constant_time_eq(secret.as_bytes(), provided.as_bytes()) {
            let body = serde_json::json!({
                "code": "FORBIDDEN",
                "message": "禁止绕过 API 网关直接访问内部服务",
                "requestId": req_id.as_str(),
            });
            return (StatusCode::FORBIDDEN, Json(body)).into_response();
        }
    }

    req.extensions_mut().insert(req_id.clone());
    let mut res = next.run(req).await;
    if let Ok(value) = HeaderValue::from_str(req_id.as_str()) {
        res.headers_mut().insert(header_name, value);
    }
    res
}

/// 构造单个领域微服务的完整 Axum Router（不含重复的 CORS 与全量 API 审计，统一收口在 `api-gateway`）。
pub fn build_service_router(
    service_name: &'static str,
    domain_v1_router: Router<AppState>,
    state: AppState,
) -> Router {
    let expected_token = state.config.internal_service_token.clone();
    let health_state = HealthState {
        service_name,
        app_state: state.clone(),
    };
    let health_router = Router::new()
        .route("/healthz", post(service_health_check))
        .route("/api/v1/health", post(service_health_check))
        .with_state(health_state);

    Router::new()
        .nest("/api/v1", domain_v1_router)
        .with_state(state)
        .merge(health_router)
        .layer(middleware::from_fn_with_state(
            expected_token,
            internal_token_middleware,
        ))
        .layer(TraceLayer::new_for_http())
}

pub fn init_service_tracing(
    service_name: &str,
    filter: &str,
    log_format: &str,
    log_dir: Option<&str>,
) -> Option<WorkerGuard> {
    let env_filter = EnvFilter::try_new(filter).unwrap_or_else(|_| EnvFilter::new("info"));
    let prefix = format!("{service_name}.log");

    let (file_writer, guard) = match log_dir {
        Some(dir) => match std::fs::create_dir_all(dir).and_then(|()| {
            RollingFileAppender::builder()
                .rotation(Rotation::DAILY)
                .filename_prefix(&prefix)
                .max_log_files(30)
                .build(dir)
                .map_err(std::io::Error::other)
        }) {
            Ok(appender) => {
                let (non_blocking, guard) = tracing_appender::non_blocking(appender);
                (Some(non_blocking), Some(guard))
            }
            Err(err) => {
                eprintln!(
                    "warning: failed to initialize rolling file log for '{service_name}' in '{dir}': {err}; falling back to stdout only"
                );
                (None, None)
            }
        },
        None => (None, None),
    };

    let registry = tracing_subscriber::registry().with(env_filter);

    match (log_format, file_writer) {
        ("json", Some(writer)) => {
            registry
                .with(fmt::layer().json().with_target(true))
                .with(
                    fmt::layer()
                        .json()
                        .with_ansi(false)
                        .with_target(true)
                        .with_writer(writer),
                )
                .init();
        }
        ("json", None) => {
            registry.with(fmt::layer().json().with_target(true)).init();
        }
        ("pretty", Some(writer)) => {
            registry
                .with(fmt::layer().pretty().with_target(true))
                .with(
                    fmt::layer()
                        .with_ansi(false)
                        .with_target(true)
                        .with_writer(writer),
                )
                .init();
        }
        ("pretty", None) => {
            registry
                .with(fmt::layer().pretty().with_target(true))
                .init();
        }
        (_, Some(writer)) => {
            registry
                .with(fmt::layer().with_target(true))
                .with(
                    fmt::layer()
                        .with_ansi(false)
                        .with_target(true)
                        .with_writer(writer),
                )
                .init();
        }
        (_, None) => {
            registry.with(fmt::layer().with_target(true)).init();
        }
    }

    guard
}

pub async fn connect_shared_infra(
    config: &AppConfig,
    bootstrap_admin: bool,
) -> Result<Option<AppInfra>, Box<dyn std::error::Error>> {
    match config.database_url.as_deref() {
        Some(db_url) => {
            let db = connect_database(db_url).await?;
            tracing::info!("connected to PostgreSQL");

            let redis = match config.redis_url.as_deref() {
                Some(r_url) => match connect_redis(r_url).await {
                    Ok(conn) => {
                        tracing::info!("connected to Redis");
                        Some(conn)
                    }
                    Err(err) => {
                        tracing::warn!(error = %err, "Redis unavailable; falling back to PostgreSQL");
                        None
                    }
                },
                None => None,
            };

            if bootstrap_admin {
                ensure_bootstrap_admin(&db, config).await;
            }
            Ok(Some(AppInfra { db, redis }))
        }
        None => {
            tracing::warn!("DATABASE_URL not configured; running in health-only mode");
            Ok(None)
        }
    }
}

pub async fn run_domain_service(
    service_name: &'static str,
    select_port: impl FnOnce(&AppConfig) -> u16,
    build_domain_routes: impl FnOnce() -> Router<AppState>,
    bootstrap_admin: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = AppConfig::from_env()?;
    let _log_guard = init_service_tracing(
        service_name,
        &config.log_filter,
        &config.log_format,
        config.log_dir.as_deref(),
    );

    let port = select_port(&config);
    let addr = format!("{}:{port}", config.app_host);
    tracing::info!(service = service_name, ?config, addr = %addr, "starting microservice");

    if config.internal_service_token.is_none() {
        tracing::warn!(
            service = service_name,
            "INTERNAL_SERVICE_TOKEN not configured; downstream accepts direct requests in dev mode"
        );
    }

    let infra = connect_shared_infra(&config, bootstrap_admin).await?;
    let state = AppState::new(config, infra);
    let app = build_service_router(service_name, build_domain_routes(), state);
    let listener = TcpListener::bind(&addr).await?;

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;

    tracing::info!(service = service_name, "stopped cleanly");
    Ok(())
}

pub async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}

pub fn json_payload_too_large() -> Response {
    Response::builder()
        .status(StatusCode::PAYLOAD_TOO_LARGE)
        .body(Body::empty())
        .expect("build 413 response")
}
