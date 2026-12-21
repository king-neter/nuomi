//! nbs-rbac：角色与权限控制模块（已实现）。
//! 负责角色 CRUD、角色复制、成员查询、32 项权限编码校验与矩阵分配、数据范围配置（拒绝 `CUSTOM`）。
//! 分层：`domain` / `application`（Service）/ `infrastructure`（SeaORM 仓储）/ `interfaces`。

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interfaces;
