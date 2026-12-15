use async_trait::async_trait;
use chrono::{DateTime, Utc};
use thiserror::Error;
use uuid::Uuid;

use crate::auth::model::{
  AccessTokenRecord, Account, AccountSession, AuthorizationCode, Device,
  OAuthClient, RefreshToken,
};

#[derive(Debug, Error)]
pub enum StoreError {
  #[error("{0}")]
  Conflict(String),

  #[error("store operation failed: {0}")]
  Unexpected(String),
}

#[async_trait]
pub trait AuthStore: Send + Sync {
  async fn create_account(
    &self,
    account: Account,
  ) -> Result<Account, StoreError>;

  async fn find_account_by_id(
    &self,
    id: Uuid,
  ) -> Result<Option<Account>, StoreError>;

  async fn find_account_by_email(
    &self,
    email: &str,
  ) -> Result<Option<Account>, StoreError>;

  async fn change_password_and_revoke_sessions(
    &self,
    id: Uuid,
    password_hash: String,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError>;

  async fn create_session(
    &self,
    session: AccountSession,
  ) -> Result<(), StoreError>;

  async fn find_session_by_token_hash(
    &self,
    token_hash: &str,
  ) -> Result<Option<AccountSession>, StoreError>;

  async fn revoke_session(
    &self,
    token_hash: &str,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError>;

  async fn create_oauth_client(
    &self,
    client: OAuthClient,
  ) -> Result<(), StoreError>;

  async fn find_oauth_client(
    &self,
    id: Uuid,
  ) -> Result<Option<OAuthClient>, StoreError>;

  async fn create_authorization_code(
    &self,
    code: AuthorizationCode,
  ) -> Result<(), StoreError>;

  async fn find_authorization_code_by_hash(
    &self,
    code_hash: &str,
  ) -> Result<Option<AuthorizationCode>, StoreError>;
  async fn exchange_authorization_code(
    &self,
    code_hash: &str,
    access_token: AccessTokenRecord,
    refresh_token: RefreshToken,
    now: DateTime<Utc>,
  ) -> Result<bool, StoreError>;

  async fn find_refresh_token_by_hash(
    &self,
    token_hash: &str,
  ) -> Result<Option<RefreshToken>, StoreError>;

  async fn rotate_refresh_token(
    &self,
    old_id: Uuid,
    replacement: RefreshToken,
    access_token: AccessTokenRecord,
    now: DateTime<Utc>,
  ) -> Result<bool, StoreError>;

  async fn revoke_oauth_token_family(
    &self,
    family_id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError>;

  async fn find_access_token_by_jti(
    &self,
    jti: Uuid,
  ) -> Result<Option<AccessTokenRecord>, StoreError>;

  async fn revoke_access_token(
    &self,
    jti: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError>;

  async fn create_device(&self, device: Device) -> Result<(), StoreError>;
  async fn find_device_by_id(
    &self,
    id: Uuid,
  ) -> Result<Option<Device>, StoreError>;

  async fn list_devices_by_account(
    &self,
    account_id: Uuid,
  ) -> Result<Vec<Device>, StoreError>;

  async fn revoke_device(
    &self,
    id: Uuid,
    account_id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<bool, StoreError>;
}

pub struct SeaOrmAuthStore {
  database: sea_orm::DatabaseConnection,
}

impl SeaOrmAuthStore {
  pub fn new(database: sea_orm::DatabaseConnection) -> Self {
    Self { database }
  }
}

fn to_db(value: DateTime<Utc>) -> chrono::DateTime<chrono::FixedOffset> {
  value.fixed_offset()
}

fn from_db(value: chrono::DateTime<chrono::FixedOffset>) -> DateTime<Utc> {
  value.with_timezone(&Utc)
}

fn account_from_model(model: entities::accounts::Model) -> Account {
  Account {
    id: model.id,
    email: model.email,
    password_hash: model.password_hash,
    created_at: from_db(model.created_at),
    updated_at: from_db(model.updated_at),
  }
}

fn session_from_model(
  model: entities::account_sessions::Model,
) -> AccountSession {
  AccountSession {
    id: model.id,
    account_id: model.account_id,
    token_hash: model.token_hash,
    expires_at: from_db(model.expires_at),
    revoked_at: model.revoked_at.map(from_db),
    created_at: from_db(model.created_at),
  }
}

fn client_from_model(
  model: entities::oauth_clients::Model,
) -> Result<OAuthClient, StoreError> {
  let redirect_uris = serde_json::from_str(&model.redirect_uris)
    .map_err(|error| StoreError::Unexpected(error.to_string()))?;
  Ok(OAuthClient {
    id: model.id,
    name: model.name,
    redirect_uris,
    created_at: from_db(model.created_at),
  })
}

fn code_from_model(
  model: entities::oauth_authorization_codes::Model,
) -> AuthorizationCode {
  AuthorizationCode {
    id: model.id,
    code_hash: model.code_hash,
    client_id: model.client_id,
    account_id: model.account_id,
    redirect_uri: model.redirect_uri,
    scope: model.scope,
    resource: model.resource,
    code_challenge: model.code_challenge,
    code_challenge_method: model.code_challenge_method,
    expires_at: from_db(model.expires_at),
    consumed_at: model.consumed_at.map(from_db),
    created_at: from_db(model.created_at),
  }
}

fn refresh_from_model(
  model: entities::oauth_refresh_tokens::Model,
) -> RefreshToken {
  RefreshToken {
    id: model.id,
    family_id: model.family_id,
    token_hash: model.token_hash,
    account_id: model.account_id,
    client_id: model.client_id,
    scope: model.scope,
    resource: model.resource,
    expires_at: from_db(model.expires_at),
    revoked_at: model.revoked_at.map(from_db),
    replaced_by_id: model.replaced_by_id,
    created_at: from_db(model.created_at),
  }
}

fn access_from_model(
  model: entities::oauth_access_tokens::Model,
) -> AccessTokenRecord {
  AccessTokenRecord {
    jti: model.jti,
    family_id: model.family_id,
    account_id: model.account_id,
    client_id: model.client_id,
    scope: model.scope,
    resource: model.resource,
    expires_at: from_db(model.expires_at),
    revoked_at: model.revoked_at.map(from_db),
    created_at: from_db(model.created_at),
  }
}

fn device_from_model(
  model: entities::devices::Model,
) -> Result<Device, StoreError> {
  let status = crate::auth::model::DeviceStatus::parse(&model.status)
    .ok_or_else(|| {
      StoreError::Unexpected("invalid device status".to_owned())
    })?;
  Ok(Device {
    id: model.id,
    account_id: model.account_id,
    name: model.name,
    public_key: model.public_key,
    status,
    created_at: from_db(model.created_at),
    updated_at: from_db(model.updated_at),
    revoked_at: model.revoked_at.map(from_db),
  })
}

fn store_db_error(error: sea_orm::DbErr) -> StoreError {
  StoreError::Unexpected(error.to_string())
}

fn store_insert_error(error: sea_orm::DbErr) -> StoreError {
  let message = error.to_string();
  if message.contains("duplicate key") || message.contains("unique constraint")
  {
    StoreError::Conflict("resource already exists".to_owned())
  } else {
    StoreError::Unexpected(message)
  }
}

mod entities {
  pub use crate::database::entities::*;
}

use sea_orm::{
  ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set,
  TransactionTrait, sea_query::Expr,
};

#[async_trait]
impl AuthStore for SeaOrmAuthStore {
  async fn create_account(
    &self,
    account: Account,
  ) -> Result<Account, StoreError> {
    let active = entities::accounts::ActiveModel {
      id: Set(account.id),
      email: Set(account.email),
      password_hash: Set(account.password_hash),
      created_at: Set(to_db(account.created_at)),
      updated_at: Set(to_db(account.updated_at)),
    };
    let model = active
      .insert(&self.database)
      .await
      .map_err(store_insert_error)?;
    Ok(account_from_model(model))
  }

  async fn find_account_by_id(
    &self,
    id: Uuid,
  ) -> Result<Option<Account>, StoreError> {
    let model = entities::accounts::Entity::find_by_id(id)
      .one(&self.database)
      .await
      .map_err(store_db_error)?;
    Ok(model.map(account_from_model))
  }

  async fn find_account_by_email(
    &self,
    email: &str,
  ) -> Result<Option<Account>, StoreError> {
    let model = entities::accounts::Entity::find()
      .filter(entities::accounts::Column::Email.eq(email))
      .one(&self.database)
      .await
      .map_err(store_db_error)?;
    Ok(model.map(account_from_model))
  }

  async fn change_password_and_revoke_sessions(
    &self,
    id: Uuid,
    password_hash: String,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    let database = self.database.clone();
    database
      .transaction::<_, (), sea_orm::DbErr>(move |txn| {
        Box::pin(async move {
          let updated = entities::accounts::Entity::update_many()
            .col_expr(
              entities::accounts::Column::PasswordHash,
              Expr::value(password_hash),
            )
            .col_expr(
              entities::accounts::Column::UpdatedAt,
              Expr::value(to_db(now)),
            )
            .filter(entities::accounts::Column::Id.eq(id))
            .exec(txn)
            .await?;
          if updated.rows_affected != 1 {
            return Err(sea_orm::DbErr::RecordNotUpdated);
          }
          entities::account_sessions::Entity::update_many()
            .col_expr(
              entities::account_sessions::Column::RevokedAt,
              Expr::value(Some(to_db(now))),
            )
            .filter(entities::account_sessions::Column::AccountId.eq(id))
            .filter(entities::account_sessions::Column::RevokedAt.is_null())
            .exec(txn)
            .await?;
          Ok(())
        })
      })
      .await
      .map_err(|error| StoreError::Unexpected(error.to_string()))
  }

  async fn create_session(
    &self,
    session: AccountSession,
  ) -> Result<(), StoreError> {
    entities::account_sessions::ActiveModel {
      id: Set(session.id),
      account_id: Set(session.account_id),
      token_hash: Set(session.token_hash),
      expires_at: Set(to_db(session.expires_at)),
      revoked_at: Set(session.revoked_at.map(to_db)),
      created_at: Set(to_db(session.created_at)),
    }
    .insert(&self.database)
    .await
    .map_err(store_insert_error)?;
    Ok(())
  }

  async fn find_session_by_token_hash(
    &self,
    token_hash: &str,
  ) -> Result<Option<AccountSession>, StoreError> {
    let model = entities::account_sessions::Entity::find()
      .filter(entities::account_sessions::Column::TokenHash.eq(token_hash))
      .one(&self.database)
      .await
      .map_err(store_db_error)?;
    Ok(model.map(session_from_model))
  }

  async fn revoke_session(
    &self,
    token_hash: &str,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    entities::account_sessions::Entity::update_many()
      .col_expr(
        entities::account_sessions::Column::RevokedAt,
        Expr::value(Some(to_db(now))),
      )
      .filter(entities::account_sessions::Column::TokenHash.eq(token_hash))
      .filter(entities::account_sessions::Column::RevokedAt.is_null())
      .exec(&self.database)
      .await
      .map_err(store_db_error)?;
    Ok(())
  }

  async fn create_oauth_client(
    &self,
    client: OAuthClient,
  ) -> Result<(), StoreError> {
    let redirect_uris = serde_json::to_string(&client.redirect_uris)
      .map_err(|error| StoreError::Unexpected(error.to_string()))?;
    entities::oauth_clients::ActiveModel {
      id: Set(client.id),
      name: Set(client.name),
      redirect_uris: Set(redirect_uris),
      created_at: Set(to_db(client.created_at)),
    }
    .insert(&self.database)
    .await
    .map_err(store_insert_error)?;
    Ok(())
  }

  async fn find_oauth_client(
    &self,
    id: Uuid,
  ) -> Result<Option<OAuthClient>, StoreError> {
    let model = entities::oauth_clients::Entity::find_by_id(id)
      .one(&self.database)
      .await
      .map_err(store_db_error)?;
    model.map(client_from_model).transpose()
  }

  async fn create_authorization_code(
    &self,
    code: AuthorizationCode,
  ) -> Result<(), StoreError> {
    entities::oauth_authorization_codes::ActiveModel {
      id: Set(code.id),
      code_hash: Set(code.code_hash),
      client_id: Set(code.client_id),
      account_id: Set(code.account_id),
      redirect_uri: Set(code.redirect_uri),
      scope: Set(code.scope),
      resource: Set(code.resource),
      code_challenge: Set(code.code_challenge),
      code_challenge_method: Set(code.code_challenge_method),
      expires_at: Set(to_db(code.expires_at)),
      consumed_at: Set(code.consumed_at.map(to_db)),
      created_at: Set(to_db(code.created_at)),
    }
    .insert(&self.database)
    .await
    .map_err(store_insert_error)?;
    Ok(())
  }

  async fn find_authorization_code_by_hash(
    &self,
    code_hash: &str,
  ) -> Result<Option<AuthorizationCode>, StoreError> {
    let model = entities::oauth_authorization_codes::Entity::find()
      .filter(
        entities::oauth_authorization_codes::Column::CodeHash.eq(code_hash),
      )
      .one(&self.database)
      .await
      .map_err(store_db_error)?;
    Ok(model.map(code_from_model))
  }

  async fn exchange_authorization_code(
    &self,
    code_hash: &str,
    access_token: AccessTokenRecord,
    refresh_token: RefreshToken,
    now: DateTime<Utc>,
  ) -> Result<bool, StoreError> {
    let database = self.database.clone();
    let code_hash = code_hash.to_owned();
    database
      .transaction::<_, bool, sea_orm::DbErr>(move |txn| {
        Box::pin(async move {
          let consumed =
            entities::oauth_authorization_codes::Entity::update_many()
              .col_expr(
                entities::oauth_authorization_codes::Column::ConsumedAt,
                Expr::value(Some(to_db(now))),
              )
              .filter(
                entities::oauth_authorization_codes::Column::CodeHash
                  .eq(code_hash),
              )
              .filter(
                entities::oauth_authorization_codes::Column::ConsumedAt
                  .is_null(),
              )
              .filter(
                entities::oauth_authorization_codes::Column::ExpiresAt
                  .gt(to_db(now)),
              )
              .exec(txn)
              .await?;
          if consumed.rows_affected != 1 {
            return Ok(false);
          }
          entities::oauth_access_tokens::ActiveModel {
            jti: Set(access_token.jti),
            family_id: Set(access_token.family_id),
            account_id: Set(access_token.account_id),
            client_id: Set(access_token.client_id),
            scope: Set(access_token.scope),
            resource: Set(access_token.resource),
            expires_at: Set(to_db(access_token.expires_at)),
            revoked_at: Set(access_token.revoked_at.map(to_db)),
            created_at: Set(to_db(access_token.created_at)),
          }
          .insert(txn)
          .await?;
          entities::oauth_refresh_tokens::ActiveModel {
            id: Set(refresh_token.id),
            family_id: Set(refresh_token.family_id),
            token_hash: Set(refresh_token.token_hash),
            account_id: Set(refresh_token.account_id),
            client_id: Set(refresh_token.client_id),
            scope: Set(refresh_token.scope),
            resource: Set(refresh_token.resource),
            expires_at: Set(to_db(refresh_token.expires_at)),
            revoked_at: Set(refresh_token.revoked_at.map(to_db)),
            replaced_by_id: Set(refresh_token.replaced_by_id),
            created_at: Set(to_db(refresh_token.created_at)),
          }
          .insert(txn)
          .await?;
          Ok(true)
        })
      })
      .await
      .map_err(|error| StoreError::Unexpected(error.to_string()))
  }

  async fn find_refresh_token_by_hash(
    &self,
    token_hash: &str,
  ) -> Result<Option<RefreshToken>, StoreError> {
    let model = entities::oauth_refresh_tokens::Entity::find()
      .filter(entities::oauth_refresh_tokens::Column::TokenHash.eq(token_hash))
      .one(&self.database)
      .await
      .map_err(store_db_error)?;
    Ok(model.map(refresh_from_model))
  }

  async fn rotate_refresh_token(
    &self,
    old_id: Uuid,
    replacement: RefreshToken,
    access_token: AccessTokenRecord,
    now: DateTime<Utc>,
  ) -> Result<bool, StoreError> {
    let database = self.database.clone();
    database
      .transaction::<_, bool, sea_orm::DbErr>(move |txn| {
        Box::pin(async move {
          let rotated = entities::oauth_refresh_tokens::Entity::update_many()
            .col_expr(
              entities::oauth_refresh_tokens::Column::RevokedAt,
              Expr::value(Some(to_db(now))),
            )
            .col_expr(
              entities::oauth_refresh_tokens::Column::ReplacedById,
              Expr::value(Some(replacement.id)),
            )
            .filter(entities::oauth_refresh_tokens::Column::Id.eq(old_id))
            .filter(entities::oauth_refresh_tokens::Column::RevokedAt.is_null())
            .exec(txn)
            .await?;
          if rotated.rows_affected != 1 {
            // A previously observed token that can no longer be rotated is a
            // replay candidate. Revoke its family in this same transaction so
            // a failure cannot leave the winning replacement active.
            entities::oauth_refresh_tokens::Entity::update_many()
              .col_expr(
                entities::oauth_refresh_tokens::Column::RevokedAt,
                Expr::value(Some(to_db(now))),
              )
              .filter(
                entities::oauth_refresh_tokens::Column::FamilyId
                  .eq(replacement.family_id),
              )
              .filter(
                entities::oauth_refresh_tokens::Column::RevokedAt.is_null(),
              )
              .exec(txn)
              .await?;
            entities::oauth_access_tokens::Entity::update_many()
              .col_expr(
                entities::oauth_access_tokens::Column::RevokedAt,
                Expr::value(Some(to_db(now))),
              )
              .filter(
                entities::oauth_access_tokens::Column::FamilyId
                  .eq(replacement.family_id),
              )
              .filter(
                entities::oauth_access_tokens::Column::RevokedAt.is_null(),
              )
              .exec(txn)
              .await?;
            return Ok(false);
          }
          entities::oauth_refresh_tokens::ActiveModel {
            id: Set(replacement.id),
            family_id: Set(replacement.family_id),
            token_hash: Set(replacement.token_hash),
            account_id: Set(replacement.account_id),
            client_id: Set(replacement.client_id),
            scope: Set(replacement.scope),
            resource: Set(replacement.resource),
            expires_at: Set(to_db(replacement.expires_at)),
            revoked_at: Set(replacement.revoked_at.map(to_db)),
            replaced_by_id: Set(replacement.replaced_by_id),
            created_at: Set(to_db(replacement.created_at)),
          }
          .insert(txn)
          .await?;
          entities::oauth_access_tokens::ActiveModel {
            jti: Set(access_token.jti),
            family_id: Set(access_token.family_id),
            account_id: Set(access_token.account_id),
            client_id: Set(access_token.client_id),
            scope: Set(access_token.scope),
            resource: Set(access_token.resource),
            expires_at: Set(to_db(access_token.expires_at)),
            revoked_at: Set(access_token.revoked_at.map(to_db)),
            created_at: Set(to_db(access_token.created_at)),
          }
          .insert(txn)
          .await?;
          Ok(true)
        })
      })
      .await
      .map_err(|error| StoreError::Unexpected(error.to_string()))
  }

  async fn revoke_oauth_token_family(
    &self,
    family_id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    let database = self.database.clone();
    database
      .transaction::<_, (), sea_orm::DbErr>(move |txn| {
        Box::pin(async move {
          entities::oauth_refresh_tokens::Entity::update_many()
            .col_expr(
              entities::oauth_refresh_tokens::Column::RevokedAt,
              Expr::value(Some(to_db(now))),
            )
            .filter(
              entities::oauth_refresh_tokens::Column::FamilyId.eq(family_id),
            )
            .filter(entities::oauth_refresh_tokens::Column::RevokedAt.is_null())
            .exec(txn)
            .await?;
          entities::oauth_access_tokens::Entity::update_many()
            .col_expr(
              entities::oauth_access_tokens::Column::RevokedAt,
              Expr::value(Some(to_db(now))),
            )
            .filter(
              entities::oauth_access_tokens::Column::FamilyId.eq(family_id),
            )
            .filter(entities::oauth_access_tokens::Column::RevokedAt.is_null())
            .exec(txn)
            .await?;
          Ok(())
        })
      })
      .await
      .map_err(|error| StoreError::Unexpected(error.to_string()))
  }

  async fn find_access_token_by_jti(
    &self,
    jti: Uuid,
  ) -> Result<Option<AccessTokenRecord>, StoreError> {
    let model = entities::oauth_access_tokens::Entity::find_by_id(jti)
      .one(&self.database)
      .await
      .map_err(store_db_error)?;
    Ok(model.map(access_from_model))
  }

  async fn revoke_access_token(
    &self,
    jti: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    entities::oauth_access_tokens::Entity::update_many()
      .col_expr(
        entities::oauth_access_tokens::Column::RevokedAt,
        Expr::value(Some(to_db(now))),
      )
      .filter(entities::oauth_access_tokens::Column::Jti.eq(jti))
      .filter(entities::oauth_access_tokens::Column::RevokedAt.is_null())
      .exec(&self.database)
      .await
      .map_err(store_db_error)?;
    Ok(())
  }

  async fn create_device(&self, device: Device) -> Result<(), StoreError> {
    entities::devices::ActiveModel {
      id: Set(device.id),
      account_id: Set(device.account_id),
      name: Set(device.name),
      public_key: Set(device.public_key),
      status: Set(device.status.as_str().to_owned()),
      created_at: Set(to_db(device.created_at)),
      updated_at: Set(to_db(device.updated_at)),
      revoked_at: Set(device.revoked_at.map(to_db)),
    }
    .insert(&self.database)
    .await
    .map_err(store_insert_error)?;
    Ok(())
  }

  async fn find_device_by_id(
    &self,
    id: Uuid,
  ) -> Result<Option<Device>, StoreError> {
    let model = entities::devices::Entity::find_by_id(id)
      .one(&self.database)
      .await
      .map_err(store_db_error)?;
    model.map(device_from_model).transpose()
  }

  async fn list_devices_by_account(
    &self,
    account_id: Uuid,
  ) -> Result<Vec<Device>, StoreError> {
    let models = entities::devices::Entity::find()
      .filter(entities::devices::Column::AccountId.eq(account_id))
      .order_by_asc(entities::devices::Column::CreatedAt)
      .all(&self.database)
      .await
      .map_err(store_db_error)?;
    models.into_iter().map(device_from_model).collect()
  }

  async fn revoke_device(
    &self,
    id: Uuid,
    account_id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<bool, StoreError> {
    let result = entities::devices::Entity::update_many()
      .col_expr(entities::devices::Column::Status, Expr::value("revoked"))
      .col_expr(
        entities::devices::Column::RevokedAt,
        Expr::value(Some(to_db(now))),
      )
      .col_expr(
        entities::devices::Column::UpdatedAt,
        Expr::value(to_db(now)),
      )
      .filter(entities::devices::Column::Id.eq(id))
      .filter(entities::devices::Column::AccountId.eq(account_id))
      .filter(entities::devices::Column::RevokedAt.is_null())
      .exec(&self.database)
      .await
      .map_err(store_db_error)?;
    Ok(result.rows_affected > 0)
  }
}

#[cfg(test)]
mod postgres_tests {
  use std::env;

  use chrono::Duration;
  use sea_orm::{Database, EntityTrait};
  use uuid::Uuid;

  use super::*;
  use crate::database::{entities, run_migrations};

  async fn postgres_store() -> (sea_orm::DatabaseConnection, SeaOrmAuthStore) {
    let _ = dotenvy::dotenv();
    let url = env::var("OUTPOST_TEST_DATABASE_URL").expect(
      "OUTPOST_TEST_DATABASE_URL must point to a dedicated test database",
    );
    let database = Database::connect(url)
      .await
      .expect("connect to the dedicated PostgreSQL test database");
    run_migrations(&database)
      .await
      .expect("apply migrations to the PostgreSQL test database");
    let store = SeaOrmAuthStore::new(database.clone());
    (database, store)
  }

  fn test_account() -> Account {
    let now = Utc::now();
    Account {
      id: Uuid::now_v7(),
      email: format!("{}@integration.outpost.test", Uuid::now_v7()),
      password_hash: "old-password-hash".to_owned(),
      created_at: now,
      updated_at: now,
    }
  }

  fn test_refresh_token(
    id: Uuid,
    family_id: Uuid,
    account_id: Uuid,
    client_id: Uuid,
    token_hash: String,
  ) -> RefreshToken {
    let now = Utc::now();
    RefreshToken {
      id,
      family_id,
      token_hash,
      account_id,
      client_id,
      scope: "outpost:read".to_owned(),
      resource: "http://127.0.0.1:8080/mcp".to_owned(),
      expires_at: now + Duration::days(1),
      revoked_at: None,
      replaced_by_id: None,
      created_at: now,
    }
  }

  fn test_access_token(
    jti: Uuid,
    family_id: Uuid,
    account_id: Uuid,
    client_id: Uuid,
  ) -> AccessTokenRecord {
    let now = Utc::now();
    AccessTokenRecord {
      jti,
      family_id: Some(family_id),
      account_id,
      client_id,
      scope: "outpost:read".to_owned(),
      resource: "http://127.0.0.1:8080/mcp".to_owned(),
      expires_at: now + Duration::minutes(15),
      revoked_at: None,
      created_at: now,
    }
  }

  async fn seed_refresh_token(
    store: &SeaOrmAuthStore,
    account_id: Uuid,
    client_id: Uuid,
  ) -> RefreshToken {
    let now = Utc::now();
    let family_id = Uuid::now_v7();
    let code_hash = format!("{:x}", Uuid::now_v7());
    let refresh_token = test_refresh_token(
      Uuid::now_v7(),
      family_id,
      account_id,
      client_id,
      format!("{:x}", Uuid::now_v7()),
    );
    let access_token =
      test_access_token(Uuid::now_v7(), family_id, account_id, client_id);
    store
      .create_authorization_code(AuthorizationCode {
        id: Uuid::now_v7(),
        code_hash: code_hash.clone(),
        client_id,
        account_id,
        redirect_uri: "http://127.0.0.1/callback".to_owned(),
        scope: "outpost:read".to_owned(),
        resource: "http://127.0.0.1:8080/mcp".to_owned(),
        code_challenge: "test-challenge".to_owned(),
        code_challenge_method: "S256".to_owned(),
        expires_at: now + Duration::minutes(5),
        consumed_at: None,
        created_at: now,
      })
      .await
      .unwrap();
    assert!(
      store
        .exchange_authorization_code(
          &code_hash,
          access_token,
          refresh_token.clone(),
          now,
        )
        .await
        .unwrap()
    );
    refresh_token
  }

  async fn cleanup(
    database: &sea_orm::DatabaseConnection,
    account_id: Uuid,
    client_id: Option<Uuid>,
  ) {
    let _ = entities::accounts::Entity::delete_by_id(account_id)
      .exec(database)
      .await;
    if let Some(client_id) = client_id {
      let _ = entities::oauth_clients::Entity::delete_by_id(client_id)
        .exec(database)
        .await;
    }
  }

  #[tokio::test]
  #[ignore = "requires OUTPOST_TEST_DATABASE_URL pointing to an isolated PostgreSQL database"]
  async fn postgres_password_change_updates_password_and_revokes_sessions_atomically()
   {
    let (database, store) = postgres_store().await;

    let account = test_account();
    store.create_account(account.clone()).await.unwrap();
    let token_hash = format!("{:x}", Uuid::now_v7());
    let now = Utc::now();
    store
      .create_session(AccountSession {
        id: Uuid::now_v7(),
        account_id: account.id,
        token_hash: token_hash.clone(),
        expires_at: now + Duration::days(1),
        revoked_at: None,
        created_at: now,
      })
      .await
      .unwrap();

    store
      .change_password_and_revoke_sessions(
        account.id,
        "new-password-hash".to_owned(),
        now,
      )
      .await
      .unwrap();

    let updated_account =
      store.find_account_by_id(account.id).await.unwrap().unwrap();
    let updated_session = store
      .find_session_by_token_hash(&token_hash)
      .await
      .unwrap()
      .unwrap();

    assert_eq!(updated_account.password_hash, "new-password-hash");
    assert_eq!(
      updated_session.revoked_at.unwrap().timestamp_micros(),
      now.timestamp_micros()
    );

    cleanup(&database, account.id, None).await;
    database.close().await.unwrap();
  }

  #[tokio::test]
  #[ignore = "requires OUTPOST_TEST_DATABASE_URL pointing to an isolated PostgreSQL database"]
  async fn postgres_refresh_rotation_allows_only_one_concurrent_winner() {
    let (database, store) = postgres_store().await;

    let account = test_account();
    store.create_account(account.clone()).await.unwrap();
    let client_id = Uuid::now_v7();
    let now = Utc::now();
    store
      .create_oauth_client(OAuthClient {
        id: client_id,
        name: "PostgreSQL integration test".to_owned(),
        redirect_uris: vec!["http://127.0.0.1/callback".to_owned()],
        created_at: now,
      })
      .await
      .unwrap();

    let old = seed_refresh_token(&store, account.id, client_id).await;
    let family_id = old.family_id;

    let replacement_a = test_refresh_token(
      Uuid::now_v7(),
      family_id,
      account.id,
      client_id,
      format!("{:x}", Uuid::now_v7()),
    );
    let replacement_b = test_refresh_token(
      Uuid::now_v7(),
      family_id,
      account.id,
      client_id,
      format!("{:x}", Uuid::now_v7()),
    );
    let access_a =
      test_access_token(Uuid::now_v7(), family_id, account.id, client_id);
    let access_b =
      test_access_token(Uuid::now_v7(), family_id, account.id, client_id);

    let (result_a, result_b) = tokio::join!(
      store.rotate_refresh_token(
        old.id,
        replacement_a.clone(),
        access_a.clone(),
        Utc::now(),
      ),
      store.rotate_refresh_token(
        old.id,
        replacement_b.clone(),
        access_b.clone(),
        Utc::now(),
      ),
    );
    let result_a = result_a.unwrap();
    let result_b = result_b.unwrap();

    assert_ne!(result_a, result_b, "exactly one rotation must win");

    let old_after = store
      .find_refresh_token_by_hash(&old.token_hash)
      .await
      .unwrap()
      .unwrap();
    assert!(old_after.revoked_at.is_some());
    let winning_id = old_after.replaced_by_id.unwrap();
    assert!(winning_id == replacement_a.id || winning_id == replacement_b.id);

    let replacement_a_after = store
      .find_refresh_token_by_hash(&replacement_a.token_hash)
      .await
      .unwrap();
    let replacement_b_after = store
      .find_refresh_token_by_hash(&replacement_b.token_hash)
      .await
      .unwrap();
    assert_eq!(replacement_a_after.is_some(), result_a);
    assert_eq!(replacement_b_after.is_some(), result_b);
    let winning_refresh = if result_a {
      replacement_a_after.unwrap()
    } else {
      replacement_b_after.unwrap()
    };
    assert!(
      winning_refresh.revoked_at.is_some(),
      "the losing concurrent request must revoke the winning refresh token family"
    );

    let access_a_after =
      store.find_access_token_by_jti(access_a.jti).await.unwrap();
    let access_b_after =
      store.find_access_token_by_jti(access_b.jti).await.unwrap();
    assert_eq!(access_a_after.is_some(), result_a);
    assert_eq!(access_b_after.is_some(), result_b);
    let winning_access = if result_a {
      access_a_after.unwrap()
    } else {
      access_b_after.unwrap()
    };
    assert!(winning_access.revoked_at.is_some());

    cleanup(&database, account.id, Some(client_id)).await;
    database.close().await.unwrap();
  }

  #[tokio::test]
  #[ignore = "requires OUTPOST_TEST_DATABASE_URL pointing to an isolated PostgreSQL database"]
  async fn postgres_refresh_rotation_rolls_back_if_access_token_insert_fails() {
    let (database, store) = postgres_store().await;

    let account = test_account();
    store.create_account(account.clone()).await.unwrap();
    let client_id = Uuid::now_v7();
    let now = Utc::now();
    store
      .create_oauth_client(OAuthClient {
        id: client_id,
        name: "PostgreSQL rollback test".to_owned(),
        redirect_uris: vec!["http://127.0.0.1/callback".to_owned()],
        created_at: now,
      })
      .await
      .unwrap();

    let old = seed_refresh_token(&store, account.id, client_id).await;
    let family_id = old.family_id;

    let replacement = test_refresh_token(
      Uuid::now_v7(),
      family_id,
      account.id,
      client_id,
      format!("{:x}", Uuid::now_v7()),
    );
    let invalid_access =
      test_access_token(Uuid::now_v7(), family_id, account.id, Uuid::now_v7());

    assert!(
      store
        .rotate_refresh_token(
          old.id,
          replacement.clone(),
          invalid_access,
          Utc::now()
        )
        .await
        .is_err()
    );

    let old_after = store
      .find_refresh_token_by_hash(&old.token_hash)
      .await
      .unwrap()
      .unwrap();
    assert!(old_after.revoked_at.is_none());
    assert!(old_after.replaced_by_id.is_none());
    assert!(
      store
        .find_refresh_token_by_hash(&replacement.token_hash)
        .await
        .unwrap()
        .is_none()
    );

    cleanup(&database, account.id, Some(client_id)).await;
    database.close().await.unwrap();
  }

  #[tokio::test]
  #[ignore = "requires OUTPOST_TEST_DATABASE_URL pointing to an isolated PostgreSQL database"]
  async fn postgres_authorization_code_exchange_is_single_use_under_concurrency()
   {
    let (database, store) = postgres_store().await;
    let account = test_account();
    store.create_account(account.clone()).await.unwrap();
    let client_id = Uuid::now_v7();
    let now = Utc::now();
    store
      .create_oauth_client(OAuthClient {
        id: client_id,
        name: "Authorization code concurrency test".to_owned(),
        redirect_uris: vec!["http://127.0.0.1/callback".to_owned()],
        created_at: now,
      })
      .await
      .unwrap();

    let code_hash = format!("{:x}", Uuid::now_v7());
    store
      .create_authorization_code(AuthorizationCode {
        id: Uuid::now_v7(),
        code_hash: code_hash.clone(),
        client_id,
        account_id: account.id,
        redirect_uri: "http://127.0.0.1/callback".to_owned(),
        scope: "outpost:read".to_owned(),
        resource: "http://127.0.0.1:8080/mcp".to_owned(),
        code_challenge: "test-challenge".to_owned(),
        code_challenge_method: "S256".to_owned(),
        expires_at: now + Duration::minutes(5),
        consumed_at: None,
        created_at: now,
      })
      .await
      .unwrap();

    let family_id = Uuid::now_v7();
    let access_a =
      test_access_token(Uuid::now_v7(), family_id, account.id, client_id);
    let access_b =
      test_access_token(Uuid::now_v7(), family_id, account.id, client_id);
    let refresh_a = test_refresh_token(
      Uuid::now_v7(),
      family_id,
      account.id,
      client_id,
      format!("{:x}", Uuid::now_v7()),
    );
    let refresh_b = test_refresh_token(
      Uuid::now_v7(),
      family_id,
      account.id,
      client_id,
      format!("{:x}", Uuid::now_v7()),
    );

    let (result_a, result_b) = tokio::join!(
      store.exchange_authorization_code(
        &code_hash,
        access_a.clone(),
        refresh_a.clone(),
        Utc::now(),
      ),
      store.exchange_authorization_code(
        &code_hash,
        access_b.clone(),
        refresh_b.clone(),
        Utc::now(),
      ),
    );
    let result_a = result_a.unwrap();
    let result_b = result_b.unwrap();
    assert_ne!(
      result_a, result_b,
      "authorization code must be consumed once"
    );

    assert_eq!(
      store
        .find_access_token_by_jti(access_a.jti)
        .await
        .unwrap()
        .is_some(),
      result_a
    );
    assert_eq!(
      store
        .find_access_token_by_jti(access_b.jti)
        .await
        .unwrap()
        .is_some(),
      result_b
    );
    assert_eq!(
      store
        .find_refresh_token_by_hash(&refresh_a.token_hash)
        .await
        .unwrap()
        .is_some(),
      result_a
    );
    assert_eq!(
      store
        .find_refresh_token_by_hash(&refresh_b.token_hash)
        .await
        .unwrap()
        .is_some(),
      result_b
    );

    cleanup(&database, account.id, Some(client_id)).await;
    database.close().await.unwrap();
  }

  #[tokio::test]
  #[ignore = "requires OUTPOST_TEST_DATABASE_URL pointing to an isolated PostgreSQL database"]
  async fn postgres_authorization_code_exchange_rolls_back_if_token_insert_fails()
   {
    let (database, store) = postgres_store().await;
    let account = test_account();
    store.create_account(account.clone()).await.unwrap();
    let client_id = Uuid::now_v7();
    let now = Utc::now();
    store
      .create_oauth_client(OAuthClient {
        id: client_id,
        name: "Authorization code rollback test".to_owned(),
        redirect_uris: vec!["http://127.0.0.1/callback".to_owned()],
        created_at: now,
      })
      .await
      .unwrap();

    let code_hash = format!("{:x}", Uuid::now_v7());
    store
      .create_authorization_code(AuthorizationCode {
        id: Uuid::now_v7(),
        code_hash: code_hash.clone(),
        client_id,
        account_id: account.id,
        redirect_uri: "http://127.0.0.1/callback".to_owned(),
        scope: "outpost:read".to_owned(),
        resource: "http://127.0.0.1:8080/mcp".to_owned(),
        code_challenge: "test-challenge".to_owned(),
        code_challenge_method: "S256".to_owned(),
        expires_at: now + Duration::minutes(5),
        consumed_at: None,
        created_at: now,
      })
      .await
      .unwrap();

    let family_id = Uuid::now_v7();
    let invalid_access =
      test_access_token(Uuid::now_v7(), family_id, account.id, Uuid::now_v7());
    let refresh = test_refresh_token(
      Uuid::now_v7(),
      family_id,
      account.id,
      client_id,
      format!("{:x}", Uuid::now_v7()),
    );

    assert!(
      store
        .exchange_authorization_code(
          &code_hash,
          invalid_access.clone(),
          refresh.clone(),
          Utc::now(),
        )
        .await
        .is_err()
    );

    let code_after = store
      .find_authorization_code_by_hash(&code_hash)
      .await
      .unwrap()
      .unwrap();
    assert!(code_after.consumed_at.is_none());
    assert!(
      store
        .find_access_token_by_jti(invalid_access.jti)
        .await
        .unwrap()
        .is_none()
    );
    assert!(
      store
        .find_refresh_token_by_hash(&refresh.token_hash)
        .await
        .unwrap()
        .is_none()
    );

    cleanup(&database, account.id, Some(client_id)).await;
    database.close().await.unwrap();
  }
}
