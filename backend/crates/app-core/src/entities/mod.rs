//! SeaORM 数据库实体定义（对应 PostgreSQL 业务表）。
//! 业务与管理模块的数据库访问统一经由此处实体类型完成，禁止拼接手写 SQL。

pub mod audit_logs;
pub mod business_daily;
pub mod daily_metrics;
pub mod daily_report_reviews;
pub mod dict_items;
pub mod dict_types;
pub mod menus;
pub mod permissions;
pub mod report_adjustments;
pub mod role_data_scopes;
pub mod role_menus;
pub mod role_permissions;
pub mod roles;
pub mod stores;
pub mod user_roles;
pub mod users;
pub mod workflow_definitions;
pub mod workflow_instances;
pub mod workflow_nodes;
pub mod workflow_tasks;
