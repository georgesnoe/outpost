mod auth;
mod config;
mod database;
mod error;
mod logging;
mod server;
mod state;

use tracing::{error, info};

use crate::error::AppError;

#[tokio::main]
async fn main() {
  if let Err(err) = run().await {
    eprintln!("Outpost backend failed: {err}");
    std::process::exit(1);
  }
}

async fn run() -> Result<(), AppError> {
  // Runtime-only environment loading. Configuration is never baked at build
  // time; a missing or invalid value fails startup before binding a socket.
  match dotenvy::dotenv() {
    Ok(_) => {}
    Err(dotenvy::Error::Io(error))
      if error.kind() == std::io::ErrorKind::NotFound => {}
    Err(error) => {
      return Err(AppError::Startup(format!("failed to load .env: {error}")));
    }
  }

  let config = config::AppConfig::from_env()?;
  logging::init(&config.logging.level).map_err(|err| {
    AppError::Startup(format!("failed to initialize logging: {err}"))
  })?;

  info!(
    target: "outpost::technical",
    version = env!("CARGO_PKG_VERSION"),
    bind_address = %config.server.bind_address,
    public_url = %config.auth.public_url,
    audit_retention_ms = config.audit.retention.as_millis(),
    oauth_scopes = ?config.auth.scopes,
    "starting Outpost backend"
  );

  let database = match database::connect(&config.database).await {
    Ok(database) => database,
    Err(err) => {
      error!(target: "outpost::technical", error = %err, "database connection failed");
      return Err(err.into());
    }
  };

  database::run_migrations(&database).await?;
  info!(target: "outpost::technical", "database connection established and migrations applied");

  server::run(config.server, config.auth, database).await?;
  Ok(())
}
