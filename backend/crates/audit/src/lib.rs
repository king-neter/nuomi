//! nbs-audit：审计日志模块（已实现）。
//! 负责记录登录、用户/角色/菜单变更、日报流转、Excel 导入确认等操作轨迹与分页查询。
//! 分层：`domain`（纯规则）/ `application`（服务编排）/ `infrastructure`（SeaORM 仓储）/ `interfaces`（对外契约）。

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interfaces;
