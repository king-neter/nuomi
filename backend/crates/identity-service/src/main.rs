//! 身份与用户权限微服务（默认监听 `127.0.0.1:8081`）。
//! 负责认证会话、用户、角色权限、双端菜单与审计日志查询。

use api_server::routes::identity_v1_router;
use api_server::service_runtime::run_domain_service;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    run_domain_service(
        "identity-service",
        |cfg| cfg.identity_service_port,
        identity_v1_router,
        true,
    )
    .await
}
