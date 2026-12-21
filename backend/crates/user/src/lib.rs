//! nbs-user：用户管理模块（已实现）。
//! 负责用户列表查询、创建/编辑、启停用（禁止禁用最后一个激活超管）与角色分配。
//! 分层：`domain` / `application`（Service）/ `infrastructure`（SeaORM 仓储）/ `interfaces`。

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interfaces;
