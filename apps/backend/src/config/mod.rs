use std::{
  env,
  net::{IpAddr, SocketAddr},
  time::Duration,
};

use secrecy::SecretString;
use thiserror::Error;
use url::Url;

const DEFAULT_OAUTH_SCOPES: &str = "outpost:read outpost:operate";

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

  pub auth: AuthConfig,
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
pub struct AuthConfig {
  pub token_signing_key: SecretString,

  pub public_url: String,

  pub resource_url: String,

  pub scopes: Vec<String>,

  pub default_scope: String,

  pub access_token_ttl: Duration,

  pub refresh_token_ttl: Duration,

  pub authorization_code_ttl: Duration,

  pub session_ttl: Duration,

  pub device_auth_timeout: Duration,
}

impl std::fmt::Debug for AppConfig {
  fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    formatter
      .debug_struct("AppConfig")
      .field("server", &self.server)
      .field("database", &"[REDACTED]")
      .field("logging", &self.logging)
      .field("audit", &self.audit)
      .field("auth", &"[REDACTED]")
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

impl std::fmt::Debug for AuthConfig {
  fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    formatter
      .debug_struct("AuthConfig")
      .field("token_signing_key", &"[REDACTED]")
      .field("public_url", &self.public_url)
      .field("resource_url", &self.resource_url)
      .field("scopes", &self.scopes)
      .field("default_scope", &self.default_scope)
      .field("access_token_ttl", &self.access_token_ttl)
      .field("refresh_token_ttl", &self.refresh_token_ttl)
      .field("authorization_code_ttl", &self.authorization_code_ttl)
      .field("session_ttl", &self.session_ttl)
      .field("device_auth_timeout", &self.device_auth_timeout)
      .finish()
  }
}

impl AppConfig {
  pub fn from_env() -> Result<Self, ConfigError> {
    Self::from_source(|name| env::var(name).ok())
  }

  fn from_source(
    lookup: impl Fn(&str) -> Option<String>,
  ) -> Result<Self, ConfigError> {
    let host = value_or(&lookup, "OUTPOST_HOST", "127.0.0.1");
    let port = parse_or(&lookup, "OUTPOST_PORT", 8080_u16)?;
    let ip = host
      .parse::<IpAddr>()
      .map_err(|error| ConfigError::Invalid {
        name: "OUTPOST_HOST",
        reason: error.to_string(),
      })?;
    let bind_address = SocketAddr::new(ip, port);

    let database_url = lookup("OUTPOST_DATABASE_URL")
      .or_else(|| lookup("DATABASE_URL"))
      .filter(|value| !value.trim().is_empty())
      .ok_or(ConfigError::Missing(
        "OUTPOST_DATABASE_URL (or DATABASE_URL)",
      ))?;

    let max_connections =
      parse_or(&lookup, "OUTPOST_DB_MAX_CONNECTIONS", 10_u32)?;
    if max_connections == 0 {
      return Err(ConfigError::Invalid {
        name: "OUTPOST_DB_MAX_CONNECTIONS",
        reason: "must be greater than zero".to_owned(),
      });
    }
    let min_connections =
      parse_or(&lookup, "OUTPOST_DB_MIN_CONNECTIONS", 1_u32)?;
    if min_connections > max_connections {
      return Err(ConfigError::Invalid {
        name: "OUTPOST_DB_MIN_CONNECTIONS",
        reason: "must not exceed OUTPOST_DB_MAX_CONNECTIONS".to_owned(),
      });
    }

    let retention_ms =
      parse_or(&lookup, "OUTPOST_AUDIT_RETENTION_MS", 604_800_000_u64)?;
    if retention_ms == 0 {
      return Err(ConfigError::Invalid {
        name: "OUTPOST_AUDIT_RETENTION_MS",
        reason: "must be greater than zero".to_owned(),
      });
    }
    let connect_timeout_ms =
      parse_or(&lookup, "OUTPOST_DB_CONNECT_TIMEOUT_MS", 5_000_u64)?;
    if connect_timeout_ms == 0 {
      return Err(ConfigError::Invalid {
        name: "OUTPOST_DB_CONNECT_TIMEOUT_MS",
        reason: "must be greater than zero".to_owned(),
      });
    }
    let log_level = value_or(&lookup, "OUTPOST_LOG_LEVEL", "info");

    let token_signing_key = lookup("OUTPOST_TOKEN_SIGNING_KEY")
      .filter(|value| !value.trim().is_empty())
      .ok_or(ConfigError::Missing("OUTPOST_TOKEN_SIGNING_KEY"))?;
    if token_signing_key.len() < 32 {
      return Err(ConfigError::Invalid {
        name: "OUTPOST_TOKEN_SIGNING_KEY",
        reason: "must be at least 32 bytes of cryptographically random data"
          .to_owned(),
      });
    }

    let public_url = match lookup("OUTPOST_PUBLIC_URL")
      .filter(|value| !value.trim().is_empty())
    {
      Some(value) => normalize_public_url(&value)?,
      None => format!("http://{bind_address}"),
    };
    let resource_url = format!("{public_url}/mcp");

    let scopes = match lookup("OUTPOST_OAUTH_SCOPES")
      .filter(|value| !value.trim().is_empty())
    {
      Some(value) => parse_scopes(&value)?,
      None => parse_scopes(DEFAULT_OAUTH_SCOPES)?,
    };
    let default_scope = lookup("OUTPOST_OAUTH_DEFAULT_SCOPE")
      .filter(|value| !value.trim().is_empty())
      .unwrap_or_else(|| scopes[0].clone());
    if !scopes.contains(&default_scope) {
      return Err(ConfigError::Invalid {
        name: "OUTPOST_OAUTH_DEFAULT_SCOPE",
        reason: "must be one of OUTPOST_OAUTH_SCOPES".to_owned(),
      });
    }

    let access_token_ttl = parse_bounded_secs(
      &lookup,
      "OUTPOST_ACCESS_TOKEN_TTL_SECS",
      900_u64,
      60,
      3_600,
    )?;
    let refresh_token_ttl = parse_bounded_secs(
      &lookup,
      "OUTPOST_REFRESH_TOKEN_TTL_SECS",
      2_592_000_u64,
      300,
      31_536_000,
    )?;
    let authorization_code_ttl = parse_bounded_secs(
      &lookup,
      "OUTPOST_AUTH_CODE_TTL_SECS",
      300_u64,
      30,
      600,
    )?;
    let session_ttl = parse_bounded_secs(
      &lookup,
      "OUTPOST_SESSION_TTL_SECS",
      43_200_u64,
      300,
      2_592_000,
    )?;
    let device_auth_timeout = parse_bounded_secs(
      &lookup,
      "OUTPOST_DEVICE_AUTH_TIMEOUT_SECS",
      30_u64,
      5,
      300,
    )?;

    Ok(Self {
      server: ServerConfig { bind_address },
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
      auth: AuthConfig {
        token_signing_key: SecretString::new(token_signing_key.into()),
        public_url,
        resource_url,
        scopes,
        default_scope,
        access_token_ttl,
        refresh_token_ttl,
        authorization_code_ttl,
        session_ttl,
        device_auth_timeout,
      },
    })
  }
}

fn normalize_public_url(value: &str) -> Result<String, ConfigError> {
  let trimmed = value.trim().trim_end_matches('/');
  let url = Url::parse(trimmed).map_err(|error| ConfigError::Invalid {
    name: "OUTPOST_PUBLIC_URL",
    reason: error.to_string(),
  })?;
  if !matches!(url.scheme(), "http" | "https") {
    return Err(ConfigError::Invalid {
      name: "OUTPOST_PUBLIC_URL",
      reason: "must use the http or https scheme".to_owned(),
    });
  }
  if url.host_str().is_none() {
    return Err(ConfigError::Invalid {
      name: "OUTPOST_PUBLIC_URL",
      reason: "must include a host".to_owned(),
    });
  }
  if !url.username().is_empty() || url.password().is_some() {
    return Err(ConfigError::Invalid {
      name: "OUTPOST_PUBLIC_URL",
      reason: "must not contain credentials".to_owned(),
    });
  }
  if url.query().is_some() || url.fragment().is_some() {
    return Err(ConfigError::Invalid {
      name: "OUTPOST_PUBLIC_URL",
      reason: "must not contain a query or fragment".to_owned(),
    });
  }
  if url.path() != "/" && !url.path().is_empty() {
    return Err(ConfigError::Invalid {
      name: "OUTPOST_PUBLIC_URL",
      reason: "must not contain a path".to_owned(),
    });
  }
  Ok(trimmed.to_owned())
}

fn parse_scopes(value: &str) -> Result<Vec<String>, ConfigError> {
  let mut scopes = Vec::new();
  for scope in value.split(|ch: char| ch.is_whitespace() || ch == ',') {
    let scope = scope.trim();
    if scope.is_empty() {
      continue;
    }
    if !is_valid_scope(scope) {
      return Err(ConfigError::Invalid {
        name: "OUTPOST_OAUTH_SCOPES",
        reason: format!("invalid scope identifier: {scope}"),
      });
    }
    if !scopes.iter().any(|existing| existing == scope) {
      scopes.push(scope.to_owned());
    }
  }
  if scopes.is_empty() {
    return Err(ConfigError::Invalid {
      name: "OUTPOST_OAUTH_SCOPES",
      reason: "must contain at least one scope".to_owned(),
    });
  }
  Ok(scopes)
}

pub fn is_valid_scope(scope: &str) -> bool {
  !scope.is_empty()
    && scope.len() <= 64
    && scope
      .chars()
      .next()
      .is_some_and(|ch| ch.is_ascii_lowercase())
    && scope.chars().all(|ch| {
      ch.is_ascii_lowercase()
        || ch.is_ascii_digit()
        || matches!(ch, '.' | '_' | ':' | '-')
    })
}

fn parse_bounded_secs(
  lookup: &impl Fn(&str) -> Option<String>,
  name: &'static str,
  default: u64,
  min: u64,
  max: u64,
) -> Result<Duration, ConfigError> {
  let value = parse_or(lookup, name, default)?;
  if !(min..=max).contains(&value) {
    return Err(ConfigError::Invalid {
      name,
      reason: format!("must be between {min} and {max} seconds"),
    });
  }
  Ok(Duration::from_secs(value))
}

fn value_or(
  lookup: &impl Fn(&str) -> Option<String>,
  name: &'static str,
  default: &'static str,
) -> String {
  lookup(name).unwrap_or_else(|| default.to_owned())
}

fn parse_or<T>(
  lookup: &impl Fn(&str) -> Option<String>,
  name: &'static str,
  default: T,
) -> Result<T, ConfigError>
where
  T: std::str::FromStr,
  T::Err: std::fmt::Display,
{
  match lookup(name) {
    Some(value) => {
      value.parse().map_err(|error: T::Err| ConfigError::Invalid {
        name,
        reason: error.to_string(),
      })
    }
    None => Ok(default),
  }
}

#[cfg(test)]
mod tests {
  use std::collections::HashMap;

  use secrecy::ExposeSecret;

  use super::*;

  const TEST_KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef";

  fn config_from(overrides: &[(&str, &str)]) -> Result<AppConfig, ConfigError> {
    let mut values = HashMap::from([
      (
        "OUTPOST_DATABASE_URL".to_owned(),
        "postgres://outpost:secret@127.0.0.1:5432/outpost".to_owned(),
      ),
      ("OUTPOST_TOKEN_SIGNING_KEY".to_owned(), TEST_KEY.to_owned()),
    ]);
    for (name, value) in overrides {
      values.insert((*name).to_owned(), (*value).to_owned());
    }
    AppConfig::from_source(|name| values.get(name).cloned())
  }

  #[test]
  fn valid_configuration_loads_with_defaults() {
    let config = config_from(&[]).unwrap();
    assert_eq!(config.server.bind_address.to_string(), "127.0.0.1:8080");
    assert_eq!(config.auth.public_url, "http://127.0.0.1:8080");
    assert_eq!(config.auth.resource_url, "http://127.0.0.1:8080/mcp");
    assert_eq!(config.auth.default_scope, "outpost:read");
    assert_eq!(config.auth.scopes.len(), 2);
    assert_eq!(config.auth.access_token_ttl, Duration::from_secs(900));
    assert_eq!(config.auth.token_signing_key.expose_secret(), TEST_KEY);
  }

  #[test]
  fn missing_signing_key_is_rejected() {
    let error = config_from(&[("OUTPOST_TOKEN_SIGNING_KEY", "")]).unwrap_err();
    assert!(matches!(
      error,
      ConfigError::Missing("OUTPOST_TOKEN_SIGNING_KEY")
    ));
  }

  #[test]
  fn weak_signing_key_is_rejected() {
    let error =
      config_from(&[("OUTPOST_TOKEN_SIGNING_KEY", "too-short")]).unwrap_err();
    assert!(matches!(
      error,
      ConfigError::Invalid {
        name: "OUTPOST_TOKEN_SIGNING_KEY",
        ..
      }
    ));
  }

  #[test]
  fn missing_database_url_is_rejected() {
    let values = HashMap::from([(
      "OUTPOST_TOKEN_SIGNING_KEY".to_owned(),
      TEST_KEY.to_owned(),
    )]);
    let error =
      AppConfig::from_source(|name| values.get(name).cloned()).unwrap_err();
    assert!(matches!(error, ConfigError::Missing(_)));
  }

  #[test]
  fn invalid_port_and_pool_limits_are_rejected() {
    assert!(matches!(
      config_from(&[("OUTPOST_PORT", "not-a-port")]).unwrap_err(),
      ConfigError::Invalid {
        name: "OUTPOST_PORT",
        ..
      }
    ));
    assert!(matches!(
      config_from(&[
        ("OUTPOST_DB_MAX_CONNECTIONS", "2"),
        ("OUTPOST_DB_MIN_CONNECTIONS", "3"),
      ])
      .unwrap_err(),
      ConfigError::Invalid {
        name: "OUTPOST_DB_MIN_CONNECTIONS",
        ..
      }
    ));
  }

  #[test]
  fn public_url_is_normalized_and_validated() {
    let config =
      config_from(&[("OUTPOST_PUBLIC_URL", "https://outpost.example.com/")])
        .unwrap();
    assert_eq!(config.auth.public_url, "https://outpost.example.com");
    assert_eq!(config.auth.resource_url, "https://outpost.example.com/mcp");

    for invalid in [
      "ftp://outpost.example.com",
      "https://user:pass@outpost.example.com",
      "https://outpost.example.com/api",
      "https://outpost.example.com/?x=1",
      "not a url",
    ] {
      assert!(
        matches!(
          config_from(&[("OUTPOST_PUBLIC_URL", invalid)]).unwrap_err(),
          ConfigError::Invalid {
            name: "OUTPOST_PUBLIC_URL",
            ..
          }
        ),
        "expected {invalid} to be rejected"
      );
    }
  }

  #[test]
  fn invalid_scopes_and_ttls_are_rejected() {
    assert!(matches!(
      config_from(&[("OUTPOST_OAUTH_SCOPES", "Bad Scope")]).unwrap_err(),
      ConfigError::Invalid {
        name: "OUTPOST_OAUTH_SCOPES",
        ..
      }
    ));
    assert!(matches!(
      config_from(&[
        ("OUTPOST_OAUTH_SCOPES", "outpost:read outpost:operate"),
        ("OUTPOST_OAUTH_DEFAULT_SCOPE", "missing")
      ])
      .unwrap_err(),
      ConfigError::Invalid {
        name: "OUTPOST_OAUTH_DEFAULT_SCOPE",
        ..
      }
    ));
    assert!(matches!(
      config_from(&[("OUTPOST_ACCESS_TOKEN_TTL_SECS", "10")]).unwrap_err(),
      ConfigError::Invalid {
        name: "OUTPOST_ACCESS_TOKEN_TTL_SECS",
        ..
      }
    ));
  }

  #[test]
  fn debug_output_redacts_secrets() {
    let config = config_from(&[(
      "OUTPOST_DATABASE_URL",
      "postgres://outpost:very-secret@127.0.0.1:5432/outpost",
    )])
    .unwrap();
    let debug = format!("{config:?}");
    assert!(!debug.contains(TEST_KEY));
    assert!(!debug.contains("very-secret"));
    assert!(!format!("{:?}", config.database).contains("very-secret"));
    assert!(!format!("{:?}", config.auth).contains(TEST_KEY));
  }
}
