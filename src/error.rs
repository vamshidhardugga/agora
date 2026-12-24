use std::{fmt, time::Duration};

use axum::{
    Json,
    extract::rejection::{JsonRejection, PathRejection, QueryRejection},
    http::{HeaderValue, StatusCode, header::RETRY_AFTER},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use sqlx::{error::ErrorKind, migrate::MigrateError};
use tokio::task::JoinError;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug)]
pub enum Error {
    InvalidEmail,
    PasswordTooShort,
    WrongPassword,
    Unauthenticated,
    Forbidden,
    QuestionNotFound,
    RouteNotFound,
    MethodNotAllowed,
    TooManyRequests { retry_after: Duration },
    InvalidRequest { status: StatusCode, message: String },
    PasswordHash(argon2::Error),
    BackgroundTask(JoinError),
    Database(sqlx::Error),
    Migration(MigrateError),
    Io(std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEmail => write!(f, "Invalid email address"),
            Self::PasswordTooShort => write!(f, "Password must have at least 8 characters"),
            Self::WrongPassword => write!(f, "Wrong email or password"),
            Self::Unauthenticated => write!(f, "Missing, invalid or expired token"),
            Self::Forbidden => write!(f, "Only the owner can change this question"),
            Self::QuestionNotFound => write!(f, "Question not found"),
            Self::RouteNotFound => write!(f, "Route not found"),
            Self::MethodNotAllowed => write!(f, "Method not allowed"),
            Self::TooManyRequests { .. } => write!(f, "Too many requests, try again later"),
            Self::InvalidRequest { message, .. } => write!(f, "{message}"),
            Self::PasswordHash(err) => write!(f, "Cannot hash or verify password: {err}"),
            Self::BackgroundTask(err) => write!(f, "Background task failed: {err}"),
            Self::Database(err) => write!(f, "Database error: {err}"),
            Self::Migration(err) => write!(f, "Cannot migrate database: {err}"),
            Self::Io(err) => write!(f, "I/O error: {err}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::PasswordHash(err) => Some(err),
            Self::BackgroundTask(err) => Some(err),
            Self::Database(err) => Some(err),
            Self::Migration(err) => Some(err),
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<JsonRejection> for Error {
    fn from(rejection: JsonRejection) -> Self {
        Self::InvalidRequest {
            status: rejection.status(),
            message: rejection.body_text(),
        }
    }
}

impl From<PathRejection> for Error {
    fn from(rejection: PathRejection) -> Self {
        Self::InvalidRequest {
            status: rejection.status(),
            message: rejection.body_text(),
        }
    }
}

impl From<QueryRejection> for Error {
    fn from(rejection: QueryRejection) -> Self {
        Self::InvalidRequest {
            status: rejection.status(),
            message: rejection.body_text(),
        }
    }
}

impl From<argon2::Error> for Error {
    fn from(err: argon2::Error) -> Self {
        Self::PasswordHash(err)
    }
}

impl From<JoinError> for Error {
    fn from(err: JoinError) -> Self {
        Self::BackgroundTask(err)
    }
}

impl From<sqlx::Error> for Error {
    fn from(err: sqlx::Error) -> Self {
        Self::Database(err)
    }
}

impl From<MigrateError> for Error {
    fn from(err: MigrateError) -> Self {
        Self::Migration(err)
    }
}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

impl Error {
    fn client_response(&self) -> (StatusCode, String) {
        let status = match self {
            Self::InvalidEmail | Self::PasswordTooShort => StatusCode::UNPROCESSABLE_ENTITY,
            Self::WrongPassword | Self::Unauthenticated => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::QuestionNotFound | Self::RouteNotFound => StatusCode::NOT_FOUND,
            Self::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            Self::TooManyRequests { .. } => StatusCode::TOO_MANY_REQUESTS,
            Self::InvalidRequest { status, .. } => *status,
            Self::Database(err) => return database_response(err),
            Self::PasswordHash(_) | Self::BackgroundTask(_) | Self::Migration(_) | Self::Io(_) => {
                return internal_error();
            }
        };
        (status, self.to_string())
    }
}

fn internal_error() -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error".to_string())
}

fn database_response(err: &sqlx::Error) -> (StatusCode, String) {
    match err {
        sqlx::Error::PoolTimedOut | sqlx::Error::PoolClosed | sqlx::Error::Io(_) => {
            (StatusCode::SERVICE_UNAVAILABLE, "Service Unavailable".to_string())
        }
        sqlx::Error::Database(err) => match err.kind() {
            ErrorKind::UniqueViolation => (StatusCode::CONFLICT, "Account already exists".to_string()),
            ErrorKind::ForeignKeyViolation => (StatusCode::NOT_FOUND, Error::QuestionNotFound.to_string()),
            _ if err.code().is_some_and(|code| code.starts_with("22")) => {
                (StatusCode::UNPROCESSABLE_ENTITY, "Invalid data".to_string())
            }
            _ => internal_error(),
        },
        _ => internal_error(),
    }
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (status, error) = self.client_response();
        if status.is_server_error() {
            tracing::error!("{self}");
        }
        let mut response = (status, Json(ErrorBody { error })).into_response();
        if let Self::TooManyRequests { retry_after } = self {
            let seconds = HeaderValue::from(retry_after.as_secs() + 1);
            response.headers_mut().insert(RETRY_AFTER, seconds);
        }
        response
    }
}
