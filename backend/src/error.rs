use axum::{http::StatusCode, response::{IntoResponse, Response}, Json};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    BadRequest(String),
    #[error("database error")]
    Db(#[from] sqlx::Error),
    #[error("internal error")]
    Other(#[from] anyhow::Error),
}

pub type AppResult<T> = Result<T, AppError>;

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, msg) = match &self {
            AppError::NotFound(m) => (StatusCode::NOT_FOUND, m.clone()),
            AppError::BadRequest(m) => (StatusCode::BAD_REQUEST, m.clone()),
            AppError::Db(e) => { tracing::error!("db error: {e}"); (StatusCode::INTERNAL_SERVER_ERROR, "database error".to_string()) }
            AppError::Other(e) => { tracing::error!("internal error: {e:#}"); (StatusCode::INTERNAL_SERVER_ERROR, "internal error".to_string()) }
        };
        (status, Json(json!({ "error": msg }))).into_response()
    }
}
