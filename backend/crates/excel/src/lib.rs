//! nbs-excel：Excel 导入与导出引擎（已实现）。
//! 负责 `.xlsx` 文件安全校验、SHA-256 查重、23 列模板解析、字段级冲突预览、事务确认入库，
//! 以及带公式注入防护的模板/日报/月报 `.xlsx` 真实导出。
//! 分层：`domain`（纯校验与列映射）/ `application`（导入导出 Service）/ `infrastructure`（SeaORM 仓储）/ `interfaces`。

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interfaces;
