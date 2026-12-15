use axum::{
  http::{HeaderValue, StatusCode, header::WWW_AUTHENTICATE},
  response::{IntoResponse, Response},
};
use serde::Serialize;
use thiserror::Error;

use crate::config::ConfigError;

#[derive(Debug, Error)]
pub enum AppError {
  #[error(transparent)]
  Configuration(#[from] ConfigError),

  #[error("application startup failed: {0}")]
  Startup(String),

  #[error("database operation failed: {0}")]
  Database(#[from] sea_orm::DbErr),

  #[error("I/O operation failed: {0}")]
  Io(#[from] std::io::Error),

  #[error(transparent)]
  Authentication(#[from] AuthError),
}

/// Domain errors for account, OAuth, and device authentication.
///
/// The messages on these variants are safe to return to clients. Internal
/// failures are logged separately and rendered as a generic message.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AuthError {
  #[error("{message}")]
  Validation {
    field: &'static str,
    message: String,
  },

  #[error("invalid email or password")]
  InvalidCredentials,

  #[error("authentication required")]
  Unauthenticated,

  #[error("{message}")]
  Conflict { message: String },

  #[error("resource not found")]
  NotFound,

  #[error("{message}")]
  InvalidRequest { message: String },

  #[error("{message}")]
  InvalidScope { message: String },

  #[error("client authentication failed")]
  InvalidClient,

  #[error("{message}")]
  InvalidGrant { message: String },

  #[error("unsupported grant type")]
  UnsupportedGrantType,

  #[error("unsupported response type")]
  UnsupportedResponseType,

  #[error("invalid or expired authentication token")]
  InvalidToken,

  #[error("device authentication failed")]
  DeviceAuthenticationFailed,

  #[error("device registration has been revoked")]
  DeviceRevoked,

  #[error("requested resource is unavailable")]
  NotImplemented,

  #[error("message is malformed")]
  MalformedMessage,

  #[error("internal server error")]
  Internal,
}

impl AuthError {
  pub fn validation(field: &'static str, message: impl Into<String>) -> Self {
    Self::Validation {
      field,
      message: message.into(),
    }
  }

  pub fn code(&self) -> &'static str {
    match self {
      Self::Validation { .. } => "invalid_request",
      Self::InvalidCredentials => "invalid_credentials",
      Self::Unauthenticated => "authentication_required",
      Self::Conflict { .. } => "conflict",
      Self::NotFound => "not_found",
      Self::InvalidRequest { .. } => "invalid_request",
      Self::InvalidScope { .. } => "invalid_scope",
      Self::InvalidClient => "invalid_client",
      Self::InvalidGrant { .. } => "invalid_grant",
      Self::UnsupportedGrantType => "unsupported_grant_type",
      Self::UnsupportedResponseType => "unsupported_response_type",
      Self::InvalidToken => "invalid_token",
      Self::DeviceAuthenticationFailed => "authentication_failed",
      Self::DeviceRevoked => "device_revoked",
      Self::NotImplemented => "not_implemented",
      Self::MalformedMessage => "malformed_message",
      Self::Internal => "internal_error",
    }
  }

  pub fn status(&self) -> StatusCode {
    match self {
      Self::Validation { .. }
      | Self::InvalidRequest { .. }
      | Self::InvalidScope { .. }
      | Self::InvalidGrant { .. }
      | Self::UnsupportedGrantType
      | Self::UnsupportedResponseType
      | Self::MalformedMessage => StatusCode::BAD_REQUEST,
      Self::InvalidCredentials
      | Self::Unauthenticated
      | Self::InvalidClient
      | Self::InvalidToken
      | Self::DeviceAuthenticationFailed
      | Self::DeviceRevoked => StatusCode::UNAUTHORIZED,
      Self::NotFound => StatusCode::NOT_FOUND,
      Self::Conflict { .. } => StatusCode::CONFLICT,
      Self::NotImplemented => StatusCode::NOT_IMPLEMENTED,
      Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
    }
  }

  pub fn oauth_error_code(&self) -> &'static str {
    match self {
      Self::InvalidClient => "invalid_client",
      Self::InvalidGrant { .. } => "invalid_grant",
      Self::InvalidScope { .. } => "invalid_scope",
      Self::UnsupportedGrantType => "unsupported_grant_type",
      Self::UnsupportedResponseType => "unsupported_response_type",
      Self::Unauthenticated | Self::InvalidToken => "invalid_token",
      Self::Internal => "server_error",
      _ => "invalid_request",
    }
  }

  pub fn public_message(&self) -> String {
    match self {
      Self::Internal => "internal server error".to_owned(),
      other => other.to_string(),
    }
  }
}

#[derive(Debug)]
pub struct ApiError {
  pub error: AuthError,
  bearer_challenge: Option<String>,
}

impl ApiError {
  pub fn new(error: AuthError) -> Self {
    Self {
      error,
      bearer_challenge: None,
    }
  }

  pub fn with_bearer_challenge(
    error: AuthError,
    resource_metadata_url: &str,
  ) -> Self {
    let challenge =
      format!("Bearer resource_metadata=\"{resource_metadata_url}\"");
    Self {
      error,
      bearer_challenge: Some(challenge),
    }
  }
}

impl From<AuthError> for ApiError {
  fn from(error: AuthError) -> Self {
    Self::new(error)
  }
}

#[derive(Serialize)]
struct ErrorEnvelope {
  error: ErrorBody,
}

#[derive(Serialize)]
struct ErrorBody {
  code: &'static str,
  message: String,
  retryable: bool,
  details: serde_json::Value,
}

impl IntoResponse for ApiError {
  fn into_response(self) -> Response {
    if matches!(self.error, AuthError::Internal) {
      tracing::error!(target: "outpost::technical", "returning internal error response");
    }
    let status = self.error.status();
    let body = ErrorEnvelope {
      error: ErrorBody {
        code: self.error.code(),
        message: self.error.public_message(),
        retryable: false,
        details: serde_json::json!({}),
      },
    };
    let mut response = (status, axum::Json(body)).into_response();
    let challenge = self.bearer_challenge.or_else(|| {
      (status == StatusCode::UNAUTHORIZED).then(|| "Bearer".to_owned())
    });
    if let Some(challenge) = challenge
      && let Ok(value) = HeaderValue::from_str(&challenge)
    {
      response.headers_mut().insert(WWW_AUTHENTICATE, value);
    }
    response
  }
}
