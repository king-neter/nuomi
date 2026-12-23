//! 运营日报与报表微服务（默认监听 `127.0.0.1:8084`）。
//! 负责门店查询、系统总览、营业日报 CRUD/提交审核/更正申请及月报/趋势报表。

use api_server::routes::business_v1_router;
use api_server::service_runtime::run_domain_service;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    run_domain_service(
        "business-service",
        |cfg| cfg.business_service_port,
        business_v1_router,
        false,
    )
    .await
}
