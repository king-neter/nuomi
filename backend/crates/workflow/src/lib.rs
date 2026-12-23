//! nbs-workflow：轻量级数据库驱动审批流与状态机模块。
//! 提供可配置多级节点（或签/会签、版本快照）、待办/已办任务、防自审留痕以及营业日报状态同步。

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interfaces;
