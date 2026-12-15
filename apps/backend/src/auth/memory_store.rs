use std::{
  collections::HashMap,
  sync::{Arc, RwLock},
};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::auth::{
  model::{
    AccessTokenRecord, Account, AccountSession, AuthorizationCode, Device,
    DeviceStatus, OAuthClient, RefreshToken,
  },
  store::{AuthStore, StoreError},
};

#[derive(Default)]
struct MemoryData {
  accounts: HashMap<Uuid, Account>,
  sessions: HashMap<String, AccountSession>,
  clients: HashMap<Uuid, OAuthClient>,
  codes: HashMap<String, AuthorizationCode>,
  refresh_tokens: HashMap<Uuid, RefreshToken>,
  access_tokens: HashMap<Uuid, AccessTokenRecord>,
  devices: HashMap<Uuid, Device>,
}

#[derive(Clone, Default)]
pub struct MemoryAuthStore {
  data: Arc<RwLock<MemoryData>>,
}

impl MemoryAuthStore {
  pub fn new() -> Self {
    Self::default()
  }

  fn read(&self) -> std::sync::RwLockReadGuard<'_, MemoryData> {
    self.data.read().expect("memory store lock poisoned")
  }

  fn write(&self) -> std::sync::RwLockWriteGuard<'_, MemoryData> {
    self.data.write().expect("memory store lock poisoned")
  }
}

#[async_trait]
impl AuthStore for MemoryAuthStore {
  async fn create_account(
    &self,
    account: Account,
  ) -> Result<Account, StoreError> {
    let mut data = self.write();
    if data
      .accounts
      .values()
      .any(|existing| existing.email == account.email)
    {
      return Err(StoreError::Conflict(
        "an account with this email already exists".to_owned(),
      ));
    }
    data.accounts.insert(account.id, account.clone());
    Ok(account)
  }

  async fn find_account_by_id(
    &self,
    id: Uuid,
  ) -> Result<Option<Account>, StoreError> {
    Ok(self.read().accounts.get(&id).cloned())
  }

  async fn find_account_by_email(
    &self,
    email: &str,
  ) -> Result<Option<Account>, StoreError> {
    Ok(
      self
        .read()
        .accounts
        .values()
        .find(|account| account.email == email)
        .cloned(),
    )
  }

  async fn update_account_password(
    &self,
    id: Uuid,
    password_hash: String,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    let mut data = self.write();
    let account = data
      .accounts
      .get_mut(&id)
      .ok_or_else(|| StoreError::Unexpected("account not found".to_owned()))?;
    account.password_hash = password_hash;
    account.updated_at = now;
    Ok(())
  }

  async fn create_session(
    &self,
    session: AccountSession,
  ) -> Result<(), StoreError> {
    let mut data = self.write();
    if data.sessions.contains_key(&session.token_hash) {
      return Err(StoreError::Conflict("session already exists".to_owned()));
    }
    data.sessions.insert(session.token_hash.clone(), session);
    Ok(())
  }

  async fn find_session_by_token_hash(
    &self,
    token_hash: &str,
  ) -> Result<Option<AccountSession>, StoreError> {
    Ok(self.read().sessions.get(token_hash).cloned())
  }

  async fn revoke_session(
    &self,
    token_hash: &str,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    if let Some(session) = self.write().sessions.get_mut(token_hash)
      && session.revoked_at.is_none()
    {
      session.revoked_at = Some(now);
    }
    Ok(())
  }

  async fn revoke_all_sessions(
    &self,
    account_id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    for session in self.write().sessions.values_mut() {
      if session.account_id == account_id && session.revoked_at.is_none() {
        session.revoked_at = Some(now);
      }
    }
    Ok(())
  }

  async fn create_oauth_client(
    &self,
    client: OAuthClient,
  ) -> Result<(), StoreError> {
    self.write().clients.insert(client.id, client);
    Ok(())
  }

  async fn find_oauth_client(
    &self,
    id: Uuid,
  ) -> Result<Option<OAuthClient>, StoreError> {
    Ok(self.read().clients.get(&id).cloned())
  }

  async fn create_authorization_code(
    &self,
    code: AuthorizationCode,
  ) -> Result<(), StoreError> {
    self.write().codes.insert(code.code_hash.clone(), code);
    Ok(())
  }

  async fn consume_authorization_code(
    &self,
    code_hash: &str,
    now: DateTime<Utc>,
  ) -> Result<Option<AuthorizationCode>, StoreError> {
    let mut data = self.write();
    let Some(code) = data.codes.get_mut(code_hash) else {
      return Ok(None);
    };
    if code.consumed_at.is_some() {
      return Ok(None);
    }
    code.consumed_at = Some(now);
    Ok(Some(code.clone()))
  }

  async fn create_refresh_token(
    &self,
    token: RefreshToken,
  ) -> Result<(), StoreError> {
    let mut data = self.write();
    if data
      .refresh_tokens
      .values()
      .any(|existing| existing.token_hash == token.token_hash)
    {
      return Err(StoreError::Conflict(
        "refresh token already exists".to_owned(),
      ));
    }
    data.refresh_tokens.insert(token.id, token);
    Ok(())
  }

  async fn find_refresh_token_by_hash(
    &self,
    token_hash: &str,
  ) -> Result<Option<RefreshToken>, StoreError> {
    Ok(
      self
        .read()
        .refresh_tokens
        .values()
        .find(|token| token.token_hash == token_hash)
        .cloned(),
    )
  }

  async fn rotate_refresh_token(
    &self,
    old_id: Uuid,
    replacement: RefreshToken,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    let mut data = self.write();
    let old = data.refresh_tokens.get_mut(&old_id).ok_or_else(|| {
      StoreError::Unexpected("refresh token not found".to_owned())
    })?;
    old.revoked_at = Some(now);
    old.replaced_by_id = Some(replacement.id);
    data.refresh_tokens.insert(replacement.id, replacement);
    Ok(())
  }

  async fn revoke_refresh_token(
    &self,
    id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    if let Some(token) = self.write().refresh_tokens.get_mut(&id)
      && token.revoked_at.is_none()
    {
      token.revoked_at = Some(now);
    }
    Ok(())
  }

  async fn revoke_refresh_family(
    &self,
    family_id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    for token in self.write().refresh_tokens.values_mut() {
      if token.family_id == family_id && token.revoked_at.is_none() {
        token.revoked_at = Some(now);
      }
    }
    Ok(())
  }

  async fn revoke_access_tokens_for_family(
    &self,
    family_id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    for token in self.write().access_tokens.values_mut() {
      if token.family_id == Some(family_id) && token.revoked_at.is_none() {
        token.revoked_at = Some(now);
      }
    }
    Ok(())
  }

  async fn create_access_token(
    &self,
    token: AccessTokenRecord,
  ) -> Result<(), StoreError> {
    self.write().access_tokens.insert(token.jti, token);
    Ok(())
  }

  async fn find_access_token_by_jti(
    &self,
    jti: Uuid,
  ) -> Result<Option<AccessTokenRecord>, StoreError> {
    Ok(self.read().access_tokens.get(&jti).cloned())
  }

  async fn revoke_access_token(
    &self,
    jti: Uuid,
    now: DateTime<Utc>,
  ) -> Result<(), StoreError> {
    if let Some(token) = self.write().access_tokens.get_mut(&jti)
      && token.revoked_at.is_none()
    {
      token.revoked_at = Some(now);
    }
    Ok(())
  }

  async fn create_device(&self, device: Device) -> Result<(), StoreError> {
    self.write().devices.insert(device.id, device);
    Ok(())
  }

  async fn find_device_by_id(
    &self,
    id: Uuid,
  ) -> Result<Option<Device>, StoreError> {
    Ok(self.read().devices.get(&id).cloned())
  }

  async fn list_devices_by_account(
    &self,
    account_id: Uuid,
  ) -> Result<Vec<Device>, StoreError> {
    let mut devices: Vec<Device> = self
      .read()
      .devices
      .values()
      .filter(|device| device.account_id == account_id)
      .cloned()
      .collect();
    devices.sort_by_key(|device| device.created_at);
    Ok(devices)
  }

  async fn revoke_device(
    &self,
    id: Uuid,
    account_id: Uuid,
    now: DateTime<Utc>,
  ) -> Result<bool, StoreError> {
    let mut data = self.write();
    let Some(device) = data.devices.get_mut(&id) else {
      return Ok(false);
    };
    if device.account_id != account_id || device.status == DeviceStatus::Revoked
    {
      return Ok(false);
    }
    device.status = DeviceStatus::Revoked;
    device.revoked_at = Some(now);
    device.updated_at = now;
    Ok(true)
  }
}
