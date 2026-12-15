use sea_orm::DatabaseConnection;
use sea_orm_migration::prelude::{DbErr, MigrationTrait, MigratorTrait};

use crate::database::migrations::CreateAuthTables;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
  fn migrations() -> Vec<Box<dyn MigrationTrait>> {
    vec![Box::new(CreateAuthTables)]
  }
}

pub async fn run(database: &DatabaseConnection) -> Result<(), DbErr> {
  Migrator::up(database, None).await
}
