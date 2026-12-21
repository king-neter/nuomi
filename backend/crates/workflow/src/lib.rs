//! nbs-workflow：审核状态机模块（已实现）。
//! 负责营业日报状态流转规则（`DRAFT` / `PENDING_REVIEW` / `APPROVED` / `REJECTED` / `LOCKED`）、
//! 乐观锁版本校验、禁止自审以及驳回/解锁原因非空校验。

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interfaces;
