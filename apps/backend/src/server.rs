use axum::{Router, http::StatusCode, routing::get};
use sea_orm::DatabaseConnection;
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;
use tracing::{info, warn};

use crate::config::ServerConfig;

pub async fn run(
  config: ServerConfig,
  database: DatabaseConnection,
) -> Result<(), std::io::Error> {
  let address = config.bind_address;
  let listener = TcpListener::bind(address).await?;
  let application = router(database);

  info!(
    target: "outpost::technical",
    address = %listener.local_addr()?,
    "HTTP server is listening"
  );

  axum::serve(listener, application)
    .with_graceful_shutdown(shutdown_signal())
    .await
}

fn router(database: DatabaseConnection) -> Router {
  Router::new()
    .route("/health/live", get(liveness))
    .route("/health/ready", get(move || readiness(database.clone())))
    .layer(TraceLayer::new_for_http())
}

async fn liveness() -> StatusCode {
  StatusCode::NO_CONTENT
}

async fn readiness(database: DatabaseConnection) -> StatusCode {
  match database.ping().await {
    Ok(()) => StatusCode::NO_CONTENT,
    Err(error) => {
      warn!(
        target: "outpost::technical",
        error = %error,
        "readiness check failed"
      );
      StatusCode::SERVICE_UNAVAILABLE
    }
  }
}

async fn shutdown_signal() {
  let ctrl_c = async {
    tokio::signal::ctrl_c()
      .await
      .expect("failed to install Ctrl+C handler");
  };

  #[cfg(unix)]
  let terminate = async {
    tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
      .expect("failed to install SIGTERM handler")
      .recv()
      .await;
  };

  #[cfg(not(unix))]
  let terminate = std::future::pending::<()>();

  tokio::select! {
      _ = ctrl_c => {},
      _ = terminate => {},
  }

  info!(target: "outpost::technical", "shutdown signal received");
}
