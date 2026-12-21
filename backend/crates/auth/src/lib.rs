//! nbs-auth：身份认证模块（已实现）。
//! 负责登录锁定策略、账号状态校验以及 JWT / 会话有效期规则；HTTP 入口见 `api-server/src/routes/auth.rs`。
//! 分层：`domain`（纯规则）/ `application`（服务编排）/ `infrastructure`（仓储）/ `interfaces`（对外契约）。

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interfaces;
