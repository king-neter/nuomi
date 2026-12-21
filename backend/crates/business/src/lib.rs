//! nbs-business：核心营业数据模块（已实现）。
//! 负责门店查询、乐活街店营业日报 CRUD、更正申请与审批、月报/总览/趋势统计。
//! 其中 `calc` 为纯 `rust_decimal::Decimal` 计算引擎（严禁浮点参与金额运算）。
//! 分层：`domain` / `calc` / `application`（Service）/ `infrastructure`（SeaORM 仓储）/ `interfaces`。

pub mod application;
pub mod calc;
pub mod domain;
pub mod infrastructure;
pub mod interfaces;
