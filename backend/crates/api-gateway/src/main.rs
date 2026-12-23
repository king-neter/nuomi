//! 统一 API 网关启动入口（默认监听 `127.0.0.1:8080`）。

use api_gateway::{GatewayState, build_gateway_router};
use api_server::service_runtime::{connect_shared_infra, init_service_tracing, shutdown_signal};
use app_core::AppConfig;
use std::net::SocketAddr;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = AppConfig::from_env()?;
    let _log_guard = init_service_tracing(
        "api-gateway",
        &config.log_filter,
        &config.log_format,
        config.log_dir.as_deref(),
    );

    let addr = config.bind_addr();
    tracing::info!(?config, addr = %addr, "starting api-gateway");

    let infra = connect_shared_infra(&config, false).await?;
    let state = GatewayState::new(config, infra);
    let app = build_gateway_router(state);
    let listener = TcpListener::bind(&addr).await?;

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;

    tracing::info!("api-gateway stopped cleanly");
    Ok(())
}
