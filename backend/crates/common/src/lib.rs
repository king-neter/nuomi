//! nbs-common：跨模块公共基础库。
//! 提供统一错误类型 [`AppError`]、HTTP 错误响应体 [`ErrorBody`] 与链路追踪 [`RequestId`]。

pub mod error;
pub mod request_id;

pub use error::{AppError, ErrorBody};
pub use request_id::RequestId;
