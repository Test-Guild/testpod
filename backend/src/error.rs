use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

#[derive(Debug)]
#[allow(dead_code)]
pub enum AppError {
    BadRequest(String),
    Unauthorized {
        message: String,
        www_authenticate: Option<String>,
    },
    Forbidden(String),
    NotFound(String),
    MethodNotAllowed(String),
    Conflict(String),
    PreconditionFailed(String),
    UnsupportedMediaType(String),
    TooManyRequests(String),
    Internal(String),
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
    message: String,
    status: u16,
}

impl AppError {
    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self::Unauthorized {
            message: msg.into(),
            www_authenticate: None,
        }
    }

    pub fn unauthorized_with_challenge(msg: impl Into<String>, challenge: impl Into<String>) -> Self {
        Self::Unauthorized {
            message: msg.into(),
            www_authenticate: Some(challenge.into()),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code, message, challenge) = match self {
            AppError::BadRequest(m) => (StatusCode::BAD_REQUEST, "bad_request", m, None),
            AppError::Unauthorized {
                message,
                www_authenticate,
            } => (
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                message,
                www_authenticate,
            ),
            AppError::Forbidden(m) => (StatusCode::FORBIDDEN, "forbidden", m, None),
            AppError::NotFound(m) => (StatusCode::NOT_FOUND, "not_found", m, None),
            AppError::MethodNotAllowed(m) => {
                (StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed", m, None)
            }
            AppError::Conflict(m) => (StatusCode::CONFLICT, "conflict", m, None),
            AppError::PreconditionFailed(m) => (
                StatusCode::PRECONDITION_FAILED,
                "precondition_failed",
                m,
                None,
            ),
            AppError::UnsupportedMediaType(m) => (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "unsupported_media_type",
                m,
                None,
            ),
            AppError::TooManyRequests(m) => {
                (StatusCode::TOO_MANY_REQUESTS, "too_many_requests", m, None)
            }
            AppError::Internal(m) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                m,
                None,
            ),
        };

        let body = Json(ErrorBody {
            error: code.to_string(),
            message,
            status: status.as_u16(),
        });

        let mut resp = (status, body).into_response();
        if let Some(val) = challenge
            && let Ok(hv) = HeaderValue::from_str(&val)
        {
            resp.headers_mut().insert(header::WWW_AUTHENTICATE, hv);
        }
        resp
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        match &err {
            sqlx::Error::RowNotFound => AppError::NotFound("Resource not found".to_string()),
            sqlx::Error::Database(db_err) if db_err.code().as_deref() == Some("23505") => {
                AppError::Conflict("Resource already exists (unique constraint)".to_string())
            }
            _ => {
                tracing::error!(error = %err, "Database error");
                AppError::Internal("Database operation failed".to_string())
            }
        }
    }
}
