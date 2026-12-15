use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
  pub id: Uuid,
  pub email: String,
  pub password_hash: String,
  pub created_at: DateTime<Utc>,
  pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountSession {
  pub id: Uuid,
  pub account_id: Uuid,
  pub token_hash: String,
  pub expires_at: DateTime<Utc>,
  pub revoked_at: Option<DateTime<Utc>>,
  pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OAuthClient {
  pub id: Uuid,
  pub name: String,
  pub redirect_uris: Vec<String>,
  pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorizationCode {
  pub id: Uuid,
  pub code_hash: String,
  pub client_id: Uuid,
  pub account_id: Uuid,
  pub redirect_uri: String,
  pub scope: String,
  pub resource: String,
  pub code_challenge: String,
  pub code_challenge_method: String,
  pub expires_at: DateTime<Utc>,
  pub consumed_at: Option<DateTime<Utc>>,
  pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefreshToken {
  pub id: Uuid,
  pub family_id: Uuid,
  pub token_hash: String,
  pub account_id: Uuid,
  pub client_id: Uuid,
  pub scope: String,
  pub resource: String,
  pub expires_at: DateTime<Utc>,
  pub revoked_at: Option<DateTime<Utc>>,
  pub replaced_by_id: Option<Uuid>,
  pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessTokenRecord {
  pub jti: Uuid,
  pub family_id: Option<Uuid>,
  pub account_id: Uuid,
  pub client_id: Uuid,
  pub scope: String,
  pub resource: String,
  pub expires_at: DateTime<Utc>,
  pub revoked_at: Option<DateTime<Utc>>,
  pub created_at: DateTime<Utc>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceStatus {
  Active,
  Revoked,
}

impl DeviceStatus {
  pub fn as_str(self) -> &'static str {
    match self {
      Self::Active => "active",
      Self::Revoked => "revoked",
    }
  }

  pub fn parse(value: &str) -> Option<Self> {
    match value {
      "active" => Some(Self::Active),
      "revoked" => Some(Self::Revoked),
      _ => None,
    }
  }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
  pub id: Uuid,
  pub account_id: Uuid,
  pub name: String,
  pub public_key: String,
  pub status: DeviceStatus,
  pub created_at: DateTime<Utc>,
  pub updated_at: DateTime<Utc>,
  pub revoked_at: Option<DateTime<Utc>>,
}

impl Device {
  pub fn is_active(&self) -> bool {
    self.status == DeviceStatus::Active && self.revoked_at.is_none()
  }
}
