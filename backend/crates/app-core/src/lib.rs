//! nbs-app-core：应用基础设施核心层。
//! 统一封装环境变量配置、PostgreSQL/Redis 连接池、Argon2id 密码哈希以及 19 张表 SeaORM Entity。

pub mod config;
pub mod entities;
pub mod infra;
pub mod password;

pub use config::{AppConfig, ConfigError};
pub use infra::{AppInfra, connect_database, connect_redis};
