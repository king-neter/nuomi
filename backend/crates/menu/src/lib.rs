//! nbs-menu：双端动态菜单模块（已实现）。
//! 负责管理后台（`ADMIN`）与小程序（`MINIAPP`）菜单树构建、组件白名单校验、菜单 CRUD/排序及角色菜单可见性配置。
//! 分层：`domain` / `application`（Service）/ `infrastructure`（SeaORM 仓储）/ `interfaces`。

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interfaces;
