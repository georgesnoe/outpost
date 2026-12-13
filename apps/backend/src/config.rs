use std::{
  env,
  net::{IpAddr, SocketAddr},
  time::Duration,
};

use secrecy::SecretString;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
  #[error("missing required environment variable: {0}")]
  Missing(&'static str),
  #[error("invalid value for environment variable {name}: {reason}")]
  Invalid { name: &'static str, reason: String },
}

#[derive(Clone)]
pub struct AppConfig {
  pub server: ServerConfig,
  pub database: DatabaseConfig,
  pub logging: LoggingConfig,
  pub audit: AuditConfig,
  pub security: SecurityConfig,
}

#[derive(Clone, Debug)]
pub struct ServerConfig {
  pub bind_address: SocketAddr,
}

#[derive(Clone)]
pub struct DatabaseConfig {
  pub url: SecretString,
  pub max_connections: u32,
  pub min_connections: u32,
  pub connect_timeout: Duration,
}

#[derive(Clone, Debug)]
pub struct LoggingConfig {
  pub level: String,
}

#[derive(Clone, Debug)]
pub struct AuditConfig {
  pub retention: Duration,
}

#[derive(Clone)]
pub struct SecurityConfig {
  pub token_signing_key: Option<SecretString>,
}

impl std::fmt::Debug for AppConfig {
  fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    formatter
      .debug_struct("AppConfig")
      .field("server", &self.server)
      .field("database", &"[REDACTED]")
      .field("logging", &self.logging)
      .field("audit", &self.audit)
      .field("security", &"[REDACTED]")
      .finish()
  }
}

impl std::fmt::Debug for DatabaseConfig {
  fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    formatter
      .debug_struct("DatabaseConfig")
      .field("url", &"[REDACTED]")
      .field("max_connections", &self.max_connections)
      .field("min_connections", &self.min_connections)
      .field("connect_timeout", &self.connect_timeout)
      .finish()
  }
}

impl AppConfig {
  pub fn from_env() -> Result<Self, ConfigError> {
    let host = value_or("OUTPOST_HOST", "127.0.0.1");
    let port = parse_or("OUTPOST_PORT", 8080_u16)?;
    let ip = host
      .parse::<IpAddr>()
      .map_err(|error| ConfigError::Invalid {
        name: "OUTPOST_HOST",
        reason: error.to_string(),
      })?;

    let database_url = env::var("OUTPOST_DATABASE_URL")
      .or_else(|_| env::var("DATABASE_URL"))
      .map_err(|_| {
        ConfigError::Missing("OUTPOST_DATABASE_URL (or DATABASE_URL)")
      })?;

    let max_connections = parse_or("OUTPOST_DB_MAX_CONNECTIONS", 10_u32)?;
    let min_connections = parse_or("OUTPOST_DB_MIN_CONNECTIONS", 1_u32)?;
    if min_connections > max_connections {
      return Err(ConfigError::Invalid {
        name: "OUTPOST_DB_MIN_CONNECTIONS",
        reason: "must not exceed OUTPOST_DB_MAX_CONNECTIONS".to_owned(),
      });
    }

    let retention_ms = parse_or("OUTPOST_AUDIT_RETENTION_MS", 604_800_000_u64)?;
    let connect_timeout_ms =
      parse_or("OUTPOST_DB_CONNECT_TIMEOUT_MS", 5_000_u64)?;
    let log_level = value_or("OUTPOST_LOG_LEVEL", "info");

    Ok(Self {
      server: ServerConfig {
        bind_address: SocketAddr::new(ip, port),
      },
      database: DatabaseConfig {
        url: SecretString::new(database_url.into()),
        max_connections,
        min_connections,
        connect_timeout: Duration::from_millis(connect_timeout_ms),
      },
      logging: LoggingConfig { level: log_level },
      audit: AuditConfig {
        retention: Duration::from_millis(retention_ms),
      },
      security: SecurityConfig {
        token_signing_key: env::var("OUTPOST_TOKEN_SIGNING_KEY")
          .ok()
          .filter(|value| !value.trim().is_empty())
          .map(|value| SecretString::new(value.into())),
      },
    })
  }
}

fn value_or(name: &'static str, default: &'static str) -> String {
  env::var(name).unwrap_or_else(|_| default.to_owned())
}

fn parse_or<T>(name: &'static str, default: T) -> Result<T, ConfigError>
where
  T: std::str::FromStr,
  T::Err: std::fmt::Display,
{
  match env::var(name) {
    Ok(value) => value.parse().map_err(|error: T::Err| ConfigError::Invalid {
      name,
      reason: error.to_string(),
    }),
    Err(_) => Ok(default),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn defaults_are_consistent() {
    assert_eq!(value_or("OUTPOST_TEST_UNSET", "fallback"), "fallback");
    assert_eq!(parse_or("OUTPOST_TEST_UNSET_PORT", 8080_u16).unwrap(), 8080);
  }

  #[test]
  fn duration_units_are_milliseconds() {
    assert_eq!(Duration::from_millis(604_800_000).as_secs(), 604_800);
  }
}
