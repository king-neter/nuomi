//! NBS 后端 HTTP 服务启动入口（默认监听 `127.0.0.1:8080`）。
//! 启动时仅读取进程环境变量，不自动解析 `.env` 文件。

use api_server::bootstrap::ensure_bootstrap_admin;
use api_server::build_router;
use api_server::state::AppState;
use nbs_app_core::{AppConfig, AppInfra, connect_database, connect_redis};
use tokio::net::TcpListener;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, fmt};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = AppConfig::from_env()?;
    let _log_guard = init_tracing(
        &config.log_filter,
        &config.log_format,
        config.log_dir.as_deref(),
    );

    let addr = config.bind_addr();
    tracing::info!(?config, addr = %addr, "starting NBS api-server");

    let infra = match config.database_url.as_deref() {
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

            ensure_bootstrap_admin(&db, &config).await;
            Some(AppInfra { db, redis })
        }
        None => {
            tracing::warn!("DATABASE_URL not configured; running in health-only mode");
            None
        }
    };

    let state = AppState::new(config, infra);
    let listener = TcpListener::bind(&addr).await?;
    let app = build_router(state);

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;

    tracing::info!("NBS api-server stopped cleanly");
    Ok(())
}

fn init_tracing(filter: &str, log_format: &str, log_dir: Option<&str>) -> Option<WorkerGuard> {
    let env_filter = EnvFilter::try_new(filter).unwrap_or_else(|_| EnvFilter::new("info"));

    let (file_writer, guard) = match log_dir {
        Some(dir) => match std::fs::create_dir_all(dir).and_then(|()| {
            RollingFileAppender::builder()
                .rotation(Rotation::DAILY)
                .filename_prefix("nbs-api.log")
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
                    "warning: failed to initialize rolling file log in '{dir}': {err}; falling back to stdout only"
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

async fn shutdown_signal() {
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
