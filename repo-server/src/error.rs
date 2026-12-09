use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use axum::extract::multipart::MultipartError;
use serde_json::json;
use thiserror::Error;

#[derive(Error, Debug, Clone)]
pub enum RepoError {
    #[error("IO error: {0}")]
    Io(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("Database error: {0}")]
    Database(String),

    #[error("GPG error: {0}")]
    Gpg(String),

    #[error("Package not found: {0}")]
    PackageNotFound(String),

    #[error("Invalid package: {0}")]
    InvalidPackage(String),

    #[error("Repository index error: {0}")]
    IndexError(String),

    #[error("Compression error: {0}")]
    Compression(String),

    #[error("Mirror sync error: {0}")]
    MirrorSync(String),

    #[error("CDN error: {0}")]
    Cdn(String),

    #[error("Authentication error: {0}")]
    Auth(String),

    #[error("Authorization error: {0}")]
    Authorization(String),

    #[error("Rate limit exceeded")]
    RateLimited,

    #[error("Health check failed: {0}")]
    HealthCheck(String),

    #[error("Invalid request: {0}")]
    InvalidRequest(String),

    #[error("Internal error: {0}")]
    Internal(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Conflict: {0}")]
    Conflict(String),

    #[error("Bad gateway: {0}")]
    BadGateway(String),

    #[error("Service unavailable: {0}")]
    ServiceUnavailable(String),

    #[error("Address parse error: {0}")]
    AddrParse(String),

    #[error("HTTP client error: {0}")]
    HttpClient(String),

    #[error("Walkdir error: {0}")]
    Walkdir(String),

    #[error("Multipart error: {0}")]
    Multipart(String),
}

impl From<std::io::Error> for RepoError {
    fn from(err: std::io::Error) -> Self {
        RepoError::Io(err.to_string())
    }
}

impl From<config::ConfigError> for RepoError {
    fn from(err: config::ConfigError) -> Self {
        RepoError::Config(err.to_string())
    }
}

impl From<serde_json::Error> for RepoError {
    fn from(err: serde_json::Error) -> Self {
        RepoError::Serialization(err.to_string())
    }
}

impl From<sqlx::Error> for RepoError {
    fn from(err: sqlx::Error) -> Self {
        RepoError::Database(err.to_string())
    }
}

impl From<std::net::AddrParseError> for RepoError {
    fn from(err: std::net::AddrParseError) -> Self {
        RepoError::AddrParse(err.to_string())
    }
}

impl From<reqwest::Error> for RepoError {
    fn from(err: reqwest::Error) -> Self {
        RepoError::HttpClient(err.to_string())
    }
}

impl From<walkdir::Error> for RepoError {
    fn from(err: walkdir::Error) -> Self {
        RepoError::Walkdir(err.to_string())
    }
}

impl From<MultipartError> for RepoError {
    fn from(err: MultipartError) -> Self {
        RepoError::Multipart(err.to_string())
    }
}

pub type Result<T> = std::result::Result<T, RepoError>;

impl IntoResponse for RepoError {
    fn into_response(self) -> Response {
        let status = StatusCode::from(self.clone());
        let body = Json(json!({
            "error": self.to_string(),
            "status": status.as_u16(),
        }));
        (status, body).into_response()
    }
}

impl From<RepoError> for StatusCode {
    fn from(err: RepoError) -> Self {
        match err {
            RepoError::PackageNotFound(_) => StatusCode::NOT_FOUND,
            RepoError::InvalidPackage(_) => StatusCode::BAD_REQUEST,
            RepoError::Auth(_) => StatusCode::UNAUTHORIZED,
            RepoError::Authorization(_) => StatusCode::FORBIDDEN,
            RepoError::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            RepoError::NotFound(_) => StatusCode::NOT_FOUND,
            RepoError::Conflict(_) => StatusCode::CONFLICT,
            RepoError::BadGateway(_) => StatusCode::BAD_GATEWAY,
            RepoError::ServiceUnavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}