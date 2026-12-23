//! 审批流程微服务（默认监听 `127.0.0.1:8083`）。
//! 负责审批流定义版本管理、待办/已办任务处理与实例轨迹查询。

use api_server::routes::workflow_v1_router;
use api_server::service_runtime::run_domain_service;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    run_domain_service(
        "workflow-service",
        |cfg| cfg.workflow_service_port,
        workflow_v1_router,
        false,
    )
    .await
}
