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
  async fn update_account_password(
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
  async fn revoke_all_sessions(
    &self,
    account_id: Uuid,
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
  async fn consume_authorization_code(
    &self,
    code_hash: &str,
    now: DateTime<Utc>,
  ) -> Result<Option<AuthorizationCode>, StoreError>;

  async fn create_refresh_token(
    &self,
    token: RefreshToken,
  ) -> Result<(), StoreError>;
  async fn find_refresh_token_by_hash(
    &self,
    token_hash: &str,
  ) -> Result<Option<RefreshToken>, StoreError>;
  async fn rotate_refresh_token(
    &self,
    old_id: Uuid,
    replacement: RefreshToken,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError>;
  async fn revoke_refresh_token(
    &self,
    id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError>;
  async fn revoke_refresh_family(
    &self,
    family_id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError>;
  async fn revoke_access_tokens_for_family(
    &self,
    family_id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError>;

  async fn create_access_token(
    &self,
    token: AccessTokenRecord,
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

  async fn update_account_password(
    &self,
    id: Uuid,
    password_hash: String,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    entities::accounts::Entity::update_many()
      .col_expr(
        entities::accounts::Column::PasswordHash,
        Expr::value(password_hash),
      )
      .col_expr(
        entities::accounts::Column::UpdatedAt,
        Expr::value(to_db(now)),
      )
      .filter(entities::accounts::Column::Id.eq(id))
      .exec(&self.database)
      .await
      .map_err(store_db_error)?;
    Ok(())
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

  async fn revoke_all_sessions(
    &self,
    account_id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    entities::account_sessions::Entity::update_many()
      .col_expr(
        entities::account_sessions::Column::RevokedAt,
        Expr::value(Some(to_db(now))),
      )
      .filter(entities::account_sessions::Column::AccountId.eq(account_id))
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

  async fn consume_authorization_code(
    &self,
    code_hash: &str,
    now: DateTime<Utc>,
  ) -> Result<Option<AuthorizationCode>, StoreError> {
    let result = entities::oauth_authorization_codes::Entity::update_many()
      .col_expr(
        entities::oauth_authorization_codes::Column::ConsumedAt,
        Expr::value(Some(to_db(now))),
      )
      .filter(
        entities::oauth_authorization_codes::Column::CodeHash.eq(code_hash),
      )
      .filter(entities::oauth_authorization_codes::Column::ConsumedAt.is_null())
      .exec(&self.database)
      .await
      .map_err(store_db_error)?;
    if result.rows_affected == 0 {
      return Ok(None);
    }
    let model = entities::oauth_authorization_codes::Entity::find()
      .filter(
        entities::oauth_authorization_codes::Column::CodeHash.eq(code_hash),
      )
      .one(&self.database)
      .await
      .map_err(store_db_error)?;
    Ok(model.map(code_from_model))
  }

  async fn create_refresh_token(
    &self,
    token: RefreshToken,
  ) -> Result<(), StoreError> {
    entities::oauth_refresh_tokens::ActiveModel {
      id: Set(token.id),
      family_id: Set(token.family_id),
      token_hash: Set(token.token_hash),
      account_id: Set(token.account_id),
      client_id: Set(token.client_id),
      scope: Set(token.scope),
      resource: Set(token.resource),
      expires_at: Set(to_db(token.expires_at)),
      revoked_at: Set(token.revoked_at.map(to_db)),
      replaced_by_id: Set(token.replaced_by_id),
      created_at: Set(to_db(token.created_at)),
    }
    .insert(&self.database)
    .await
    .map_err(store_insert_error)?;
    Ok(())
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
            .col_expr(
              entities::oauth_refresh_tokens::Column::ReplacedById,
              Expr::value(Some(replacement.id)),
            )
            .filter(entities::oauth_refresh_tokens::Column::Id.eq(old_id))
            .exec(txn)
            .await?;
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
          Ok(())
        })
      })
      .await
      .map_err(|error| StoreError::Unexpected(error.to_string()))?;
    Ok(())
  }

  async fn revoke_refresh_token(
    &self,
    id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    entities::oauth_refresh_tokens::Entity::update_many()
      .col_expr(
        entities::oauth_refresh_tokens::Column::RevokedAt,
        Expr::value(Some(to_db(now))),
      )
      .filter(entities::oauth_refresh_tokens::Column::Id.eq(id))
      .filter(entities::oauth_refresh_tokens::Column::RevokedAt.is_null())
      .exec(&self.database)
      .await
      .map_err(store_db_error)?;
    Ok(())
  }

  async fn revoke_refresh_family(
    &self,
    family_id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    entities::oauth_refresh_tokens::Entity::update_many()
      .col_expr(
        entities::oauth_refresh_tokens::Column::RevokedAt,
        Expr::value(Some(to_db(now))),
      )
      .filter(entities::oauth_refresh_tokens::Column::FamilyId.eq(family_id))
      .filter(entities::oauth_refresh_tokens::Column::RevokedAt.is_null())
      .exec(&self.database)
      .await
      .map_err(store_db_error)?;
    Ok(())
  }

  async fn revoke_access_tokens_for_family(
    &self,
    family_id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    entities::oauth_access_tokens::Entity::update_many()
      .col_expr(
        entities::oauth_access_tokens::Column::RevokedAt,
        Expr::value(Some(to_db(now))),
      )
      .filter(entities::oauth_access_tokens::Column::FamilyId.eq(family_id))
      .filter(entities::oauth_access_tokens::Column::RevokedAt.is_null())
      .exec(&self.database)
      .await
      .map_err(store_db_error)?;
    Ok(())
  }

  async fn create_access_token(
    &self,
    token: AccessTokenRecord,
  ) -> Result<(), StoreError> {
    entities::oauth_access_tokens::ActiveModel {
      jti: Set(token.jti),
      family_id: Set(token.family_id),
      account_id: Set(token.account_id),
      client_id: Set(token.client_id),
      scope: Set(token.scope),
      resource: Set(token.resource),
      expires_at: Set(to_db(token.expires_at)),
      revoked_at: Set(token.revoked_at.map(to_db)),
      created_at: Set(to_db(token.created_at)),
    }
    .insert(&self.database)
    .await
    .map_err(store_insert_error)?;
    Ok(())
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
