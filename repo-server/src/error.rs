use thiserror::Error;

#[derive(Error, Debug)]
pub enum RepoError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Configuration error: {0}")]
    Config(#[from] config::ConfigError),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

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
}

pub type Result<T> = std::result::Result<T, RepoError>;

impl From<RepoError> for axum::http::StatusCode {
    fn from(err: RepoError) -> Self {
        match err {
            RepoError::PackageNotFound(_) => axum::http::StatusCode::NOT_FOUND,
            RepoError::InvalidPackage(_) => axum::http::StatusCode::BAD_REQUEST,
            RepoError::Auth(_) => axum::http::StatusCode::UNAUTHORIZED,
            RepoError::Authorization(_) => axum::http::StatusCode::FORBIDDEN,
            RepoError::RateLimited => axum::http::StatusCode::TOO_MANY_REQUESTS,
            RepoError::NotFound(_) => axum::http::StatusCode::NOT_FOUND,
            RepoError::Conflict(_) => axum::http::StatusCode::CONFLICT,
            RepoError::BadGateway(_) => axum::http::StatusCode::BAD_GATEWAY,
            RepoError::ServiceUnavailable(_) => axum::http::StatusCode::SERVICE_UNAVAILABLE,
            _ => axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}