//! 数据字典微服务（默认监听 `127.0.0.1:8082`）。
//! 负责字典类型、字典项维护与公共字典数据查询。

use api_server::routes::dict_v1_router;
use api_server::service_runtime::run_domain_service;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    run_domain_service(
        "dict-service",
        |cfg| cfg.dict_service_port,
        dict_v1_router,
        false,
    )
    .await
}
