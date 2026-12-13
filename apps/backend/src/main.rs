mod config;
mod database;
mod error;
mod logging;
mod server;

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
    audit_retention_ms = config.audit.retention.as_millis(),
    token_signing_key_configured = config.security.token_signing_key.is_some(),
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

  server::run(config.server, database).await?;
  Ok(())
}
