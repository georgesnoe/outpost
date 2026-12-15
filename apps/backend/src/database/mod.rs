pub mod entities;
mod migrations;
mod migrator;

use sea_orm::{ConnectOptions, Database, DatabaseConnection, DbErr};
use secrecy::ExposeSecret;
use tracing::info;

use crate::config::DatabaseConfig;

pub async fn connect(
  config: &DatabaseConfig,
) -> Result<DatabaseConnection, DbErr> {
  let mut options = ConnectOptions::new(config.url.expose_secret().to_owned());
  options
    .max_connections(config.max_connections)
    .min_connections(config.min_connections)
    .connect_timeout(config.connect_timeout)
    .sqlx_logging(false);

  info!(
    target: "outpost::technical",
    max_connections = config.max_connections,
    min_connections = config.min_connections,
    "initializing PostgreSQL connection pool"
  );

  Database::connect(options).await
}

pub async fn run_migrations(
  database: &DatabaseConnection,
) -> Result<(), DbErr> {
  migrator::run(database).await
}
