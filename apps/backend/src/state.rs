use std::sync::Arc;

use sea_orm::DatabaseConnection;
use tokio::sync::watch;

use crate::auth::service::AuthService;

#[derive(Clone)]
pub struct AppState {
  pub auth: Arc<AuthService>,
  pub database: Option<DatabaseConnection>,
  pub shutdown: watch::Receiver<bool>,
}

impl AppState {
  pub fn new(
    auth: Arc<AuthService>,
    database: Option<DatabaseConnection>,
  ) -> Self {
    let (_sender, shutdown) = watch::channel(false);
    Self {
      auth,
      database,
      shutdown,
    }
  }

  pub fn with_shutdown(mut self, shutdown: watch::Receiver<bool>) -> Self {
    self.shutdown = shutdown;
    self
  }
}
