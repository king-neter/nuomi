use axum::Json;
use axum::response::{IntoResponse, Response};
use http::StatusCode;
use serde::Serialize;

/// 统一 API 错误响应结构（NBS V1.2 第 10.1 节）
/// 严禁在 message 中暴露 SQL、堆栈或密钥。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ErrorBody {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("请求参数错误: {message}")]
    BadRequest {
        code: String,
        message: String,
        request_id: Option<String>,
    },

    #[error("未认证: {message}")]
    Unauthorized {
        message: String,
        request_id: Option<String>,
    },

    #[error("无权执行此操作")]
    Forbidden { request_id: Option<String> },

    #[error("资源不存在: {message}")]
    NotFound {
        message: String,
        request_id: Option<String>,
    },

    #[error("状态冲突: {message}")]
    Conflict {
        code: String,
        message: String,
        request_id: Option<String>,
    },

    #[error("服务内部错误")]
    Internal { request_id: Option<String> },
}

impl AppError {
    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::BadRequest { .. } => StatusCode::BAD_REQUEST,
            Self::Unauthorized { .. } => StatusCode::UNAUTHORIZED,
            Self::Forbidden { .. } => StatusCode::FORBIDDEN,
            Self::NotFound { .. } => StatusCode::NOT_FOUND,
            Self::Conflict { .. } => StatusCode::CONFLICT,
            Self::Internal { .. } => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn to_error_body(&self) -> ErrorBody {
        match self {
            Self::BadRequest {
                code,
                message,
                request_id,
            } => ErrorBody {
                code: code.clone(),
                message: message.clone(),
                request_id: request_id.clone(),
            },
            Self::Unauthorized {
                message,
                request_id,
            } => ErrorBody {
                code: "UNAUTHORIZED".to_owned(),
                message: message.clone(),
                request_id: request_id.clone(),
            },
            Self::Forbidden { request_id } => ErrorBody {
                code: "FORBIDDEN".to_owned(),
                message: "无权执行此操作".to_owned(),
                request_id: request_id.clone(),
            },
            Self::NotFound {
                message,
                request_id,
            } => ErrorBody {
                code: "NOT_FOUND".to_owned(),
                message: message.clone(),
                request_id: request_id.clone(),
            },
            Self::Conflict {
                code,
                message,
                request_id,
            } => ErrorBody {
                code: code.clone(),
                message: message.clone(),
                request_id: request_id.clone(),
            },
            Self::Internal { request_id } => ErrorBody {
                code: "INTERNAL_ERROR".to_owned(),
                message: "服务内部错误，请稍后重试".to_owned(),
                request_id: request_id.clone(),
            },
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        (self.status_code(), Json(self.to_error_body())).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forbidden_error_matches_contract() {
        let err = AppError::Forbidden {
            request_id: Some("req-1".to_owned()),
        };
        assert_eq!(err.status_code(), StatusCode::FORBIDDEN);
        let body = err.to_error_body();
        assert_eq!(body.code, "FORBIDDEN");
        assert_eq!(body.message, "无权执行此操作");
        assert_eq!(body.request_id.as_deref(), Some("req-1"));
    }

    #[test]
    fn internal_error_hides_details() {
        let err = AppError::Internal { request_id: None };
        assert_eq!(err.status_code(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(err.to_error_body().code, "INTERNAL_ERROR");
    }
}
