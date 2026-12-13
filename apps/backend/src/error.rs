use thiserror::Error;

use crate::config::ConfigError;

#[derive(Debug, Error)]
pub enum AppError {
  #[error(transparent)]
  Configuration(#[from] ConfigError),

  #[error("application startup failed: {0}")]
  Startup(String),

  #[error("database operation failed")]
  Database(#[from] sea_orm::DbErr),

  #[error("I/O operation failed: {0}")]
  Io(#[from] std::io::Error),
}
