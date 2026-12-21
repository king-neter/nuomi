//! nbs-dict：数据字典管理模块（已实现）。
//! 负责字典类型与字典项（如 `yes_no`：`是=1`、`否=0`）的维护、校验与公共查询。
//! 分层：`domain`（纯校验）/ `application`（Service 编排与审计）/ `infrastructure`（SeaORM 仓储）/ `interfaces`。

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interfaces;
