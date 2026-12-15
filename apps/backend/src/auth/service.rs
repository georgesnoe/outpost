use std::sync::Arc;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use ed25519_dalek::{Signature, VerifyingKey};
use secrecy::ExposeSecret;
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

use crate::{
  auth::{
    clock::SharedClock,
    identifiers::{is_uuid_v7, new_id, normalize_email},
    model::{
      AccessTokenRecord, Account, AccountSession, AuthorizationCode, Device,
      DeviceStatus, OAuthClient, RefreshToken,
    },
    password::{
      hash_password, validate_password, verify_dummy_password, verify_password,
    },
    store::{AuthStore, StoreError},
    tokens::{
      AccessTokenClaims, TokenSigner, is_valid_pkce_value, random_token,
      sha256_hex, verify_pkce_s256,
    },
  },
  config::AuthConfig,
  error::AuthError,
};

const DEVICE_AUTH_PREFIX: &str = "outpost-device-auth-v1";

#[derive(Clone, Debug)]
pub struct LoginResult {
  pub account: Account,
  pub token: String,
  pub expires_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuthorizationRequest {
  pub response_type: String,
  pub client_id: String,
  pub redirect_uri: String,
  #[serde(default)]
  pub scope: Option<String>,
  pub state: String,
  #[serde(default)]
  pub resource: Option<String>,
  pub code_challenge: String,
  pub code_challenge_method: String,
}

#[derive(Clone, Debug)]
pub struct ValidationRequest {
  pub client: OAuthClient,
  pub account: Account,
  pub redirect_uri: String,
  pub scope: String,
  pub state: String,
  pub resource: String,
  pub code_challenge: String,
}

#[derive(Clone, Debug)]
pub struct AuthorizationRedirect {
  pub redirect_to: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TokenResponse {
  pub access_token: String,
  pub token_type: String,
  pub expires_in: i64,
  pub refresh_token: Option<String>,
  pub scope: String,
}

#[derive(Clone, Debug)]
pub struct ResourcePrincipal {
  pub account_id: Uuid,
  pub client_id: Uuid,
  pub scope: String,
  pub resource: String,
  pub jti: Uuid,
  pub expires_at: DateTime<Utc>,
}

pub struct AuthService {
  store: Arc<dyn AuthStore>,
  config: Arc<AuthConfig>,
  clock: SharedClock,
  signer: TokenSigner,
}

impl AuthService {
  pub fn new(
    store: Arc<dyn AuthStore>,
    config: AuthConfig,
    clock: SharedClock,
  ) -> Self {
    let signer = TokenSigner::new(
      config.token_signing_key.expose_secret().as_bytes().to_vec(),
      config.public_url.clone(),
      config.resource_url.clone(),
    );
    Self {
      store,
      config: Arc::new(config),
      clock,
      signer,
    }
  }

  pub fn config(&self) -> &AuthConfig {
    &self.config
  }

  pub(crate) fn now(&self) -> DateTime<Utc> {
    self.clock.now()
  }

  fn map_store_error(&self, error: StoreError) -> AuthError {
    match error {
      StoreError::Conflict(message) => AuthError::Conflict { message },
      StoreError::Unexpected(message) => {
        tracing::error!(
          target: "outpost::technical",
          error = %message,
          "authentication store operation failed"
        );
        AuthError::Internal
      }
    }
  }

  pub async fn register(
    &self,
    email: &str,
    password: &str,
  ) -> Result<Account, AuthError> {
    let email = normalize_email(email)?;
    validate_password(password)?;
    if self
      .store
      .find_account_by_email(&email)
      .await
      .map_err(|error| self.map_store_error(error))?
      .is_some()
    {
      return Err(AuthError::Conflict {
        message: "an account with this email already exists".to_owned(),
      });
    }
    let password_hash = hash_password(password.to_owned()).await?;
    let now = self.now();
    let account = Account {
      id: new_id(),
      email,
      password_hash,
      created_at: now,
      updated_at: now,
    };
    let account = self.store.create_account(account).await.map_err(
      |error| match error {
        StoreError::Conflict(_) => AuthError::Conflict {
          message: "an account with this email already exists".to_owned(),
        },
        StoreError::Unexpected(message) => {
          tracing::error!(
            target: "outpost::technical",
            error = %message,
            "failed to create account"
          );
          AuthError::Internal
        }
      },
    )?;
    tracing::info!(
      target: "outpost::audit",
      event = "account.registered",
      account_id = %account.id,
      "account registered"
    );
    Ok(account)
  }

  pub async fn login(
    &self,
    email: &str,
    password: &str,
  ) -> Result<LoginResult, AuthError> {
    let normalized_email = match normalize_email(email) {
      Ok(email) => email,
      Err(_) => {
        verify_dummy_password(password.to_owned()).await?;
        return Err(AuthError::InvalidCredentials);
      }
    };
    let Some(account) = self.find_account_by_email(&normalized_email).await?
    else {
      verify_dummy_password(password.to_owned()).await?;
      tracing::warn!(
        target: "outpost::audit",
        event = "auth.login_failed",
        reason = "invalid_credentials",
        "account login failed"
      );
      return Err(AuthError::InvalidCredentials);
    };
    if !verify_password(password.to_owned(), account.password_hash.clone())
      .await?
    {
      tracing::warn!(
        target: "outpost::audit",
        event = "auth.login_failed",
        reason = "invalid_credentials",
        account_id = %account.id,
        "account login failed"
      );
      return Err(AuthError::InvalidCredentials);
    }
    let now = self.now();
    let token = random_token();
    let session = AccountSession {
      id: new_id(),
      account_id: account.id,
      token_hash: sha256_hex(&token),
      expires_at: now
        + Duration::from_std(self.config.session_ttl)
          .unwrap_or(Duration::hours(12)),
      revoked_at: None,
      created_at: now,
    };
    let expires_at = session.expires_at;
    self
      .store
      .create_session(session)
      .await
      .map_err(|error| match error {
        StoreError::Conflict(message) => AuthError::Conflict { message },
        StoreError::Unexpected(message) => {
          tracing::error!(
            target: "outpost::technical",
            error = %message,
            "failed to create session"
          );
          AuthError::Internal
        }
      })?;
    tracing::info!(
      target: "outpost::audit",
      event = "auth.login_succeeded",
      account_id = %account.id,
      "account logged in"
    );
    Ok(LoginResult {
      account,
      token,
      expires_at,
    })
  }

  async fn find_account_by_email(
    &self,
    email: &str,
  ) -> Result<Option<Account>, AuthError> {
    match self.store.find_account_by_email(email).await {
      Ok(account) => Ok(account),
      Err(error) => {
        tracing::error!(
          target: "outpost::technical",
          error = %error,
          "failed to load account"
        );
        Err(AuthError::Internal)
      }
    }
  }

  pub async fn authenticate_session(
    &self,
    token: &str,
  ) -> Result<Account, AuthError> {
    if token.trim().is_empty() {
      return Err(AuthError::Unauthenticated);
    }
    let token_hash = sha256_hex(token);
    let session = self
      .store
      .find_session_by_token_hash(&token_hash)
      .await
      .map_err(|error| self.map_store_error(error))?
      .ok_or(AuthError::Unauthenticated)?;
    let now = self.now();
    if session.revoked_at.is_some() || session.expires_at <= now {
      return Err(AuthError::Unauthenticated);
    }
    let account = self
      .store
      .find_account_by_id(session.account_id)
      .await
      .map_err(|error| self.map_store_error(error))?
      .ok_or(AuthError::Unauthenticated)?;
    Ok(account)
  }

  pub async fn logout(&self, token: &str) -> Result<(), AuthError> {
    let token_hash = sha256_hex(token);
    self
      .store
      .revoke_session(&token_hash, self.now())
      .await
      .map_err(|error| self.map_store_error(error))?;
    Ok(())
  }

  pub async fn change_password(
    &self,
    session_token: &str,
    current_password: &str,
    new_password: &str,
  ) -> Result<(), AuthError> {
    let account = self.authenticate_session(session_token).await?;
    if !verify_password(
      current_password.to_owned(),
      account.password_hash.clone(),
    )
    .await?
    {
      return Err(AuthError::InvalidCredentials);
    }
    validate_password(new_password)?;
    if verify_password(new_password.to_owned(), account.password_hash.clone())
      .await?
    {
      return Err(AuthError::validation(
        "new_password",
        "new password must differ from the current password",
      ));
    }
    let password_hash = hash_password(new_password.to_owned()).await?;
    let now = self.now();
    self
      .store
      .change_password_and_revoke_sessions(account.id, password_hash, now)
      .await
      .map_err(|error| self.map_store_error(error))?;
    tracing::info!(
      target: "outpost::audit",
      event = "account.password_changed",
      account_id = %account.id,
      "account password changed and sessions revoked"
    );
    Ok(())
  }

  pub async fn register_oauth_client(
    &self,
    name: &str,
    redirect_uris: &[String],
  ) -> Result<OAuthClient, AuthError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 200 {
      return Err(AuthError::validation(
        "client_name",
        "client name must be between 1 and 200 characters",
      ));
    }
    if redirect_uris.is_empty() || redirect_uris.len() > 10 {
      return Err(AuthError::validation(
        "redirect_uris",
        "between 1 and 10 redirect URIs are required",
      ));
    }
    let mut normalized_uris = Vec::with_capacity(redirect_uris.len());
    for redirect_uri in redirect_uris {
      validate_redirect_uri(redirect_uri)?;
      let trimmed = redirect_uri.trim();
      if !normalized_uris
        .iter()
        .any(|existing: &String| existing == trimmed)
      {
        normalized_uris.push(trimmed.to_owned());
      }
    }
    let client = OAuthClient {
      id: new_id(),
      name: name.to_owned(),
      redirect_uris: normalized_uris,
      created_at: self.now(),
    };
    self
      .store
      .create_oauth_client(client.clone())
      .await
      .map_err(|error| self.map_store_error(error))?;
    Ok(client)
  }

  pub async fn validate_authorization_request(
    &self,
    session_token: &str,
    request: &AuthorizationRequest,
  ) -> Result<ValidationRequest, AuthError> {
    let account = self.authenticate_session(session_token).await?;
    if request.response_type != "code" {
      return Err(AuthError::UnsupportedResponseType);
    }
    let client_id = Uuid::parse_str(&request.client_id).map_err(|_| {
      AuthError::InvalidRequest {
        message: "unknown client_id".to_owned(),
      }
    })?;
    if !is_uuid_v7(&request.client_id) {
      return Err(AuthError::InvalidRequest {
        message: "unknown client_id".to_owned(),
      });
    }
    let client = self
      .store
      .find_oauth_client(client_id)
      .await
      .map_err(|error| self.map_store_error(error))?
      .ok_or_else(|| AuthError::InvalidRequest {
        message: "unknown client_id".to_owned(),
      })?;
    if !client
      .redirect_uris
      .iter()
      .any(|uri| uri == &request.redirect_uri)
    {
      return Err(AuthError::InvalidRequest {
        message: "redirect_uri is not registered for this client".to_owned(),
      });
    }
    if request.code_challenge_method != "S256" {
      return Err(AuthError::validation(
        "code_challenge_method",
        "only PKCE S256 is supported",
      ));
    }
    if !is_valid_pkce_value(&request.code_challenge) {
      return Err(AuthError::validation(
        "code_challenge",
        "code_challenge is invalid",
      ));
    }
    if request.state.is_empty() || request.state.len() > 512 {
      return Err(AuthError::validation(
        "state",
        "state must be between 1 and 512 characters",
      ));
    }
    let scope = self.validate_scope(request.scope.as_deref())?;
    let resource = request
      .resource
      .as_deref()
      .filter(|value| !value.trim().is_empty())
      .map(str::trim)
      .unwrap_or(&self.config.resource_url);
    if resource != self.config.resource_url {
      return Err(AuthError::InvalidRequest {
        message: "resource is not supported by this authorization server"
          .to_owned(),
      });
    }
    Ok(ValidationRequest {
      client,
      account,
      redirect_uri: request.redirect_uri.clone(),
      scope,
      state: request.state.clone(),
      resource: resource.to_owned(),
      code_challenge: request.code_challenge.clone(),
    })
  }

  pub async fn decide_authorization(
    &self,
    session_token: &str,
    request: &AuthorizationRequest,
    approve: bool,
  ) -> Result<AuthorizationRedirect, AuthError> {
    let validated = self
      .validate_authorization_request(session_token, request)
      .await?;
    if !approve {
      let redirect_to = build_redirect_uri(
        &validated.redirect_uri,
        &[("error", "access_denied"), ("state", &validated.state)],
      )?;
      tracing::info!(
        target: "outpost::audit",
        event = "oauth.authorization_denied",
        account_id = %validated.account.id,
        client_id = %validated.client.id,
        "authorization request denied"
      );
      return Ok(AuthorizationRedirect { redirect_to });
    }
    let code = random_token();
    let now = self.now();
    let authorization_code = AuthorizationCode {
      id: new_id(),
      code_hash: sha256_hex(&code),
      client_id: validated.client.id,
      account_id: validated.account.id,
      redirect_uri: validated.redirect_uri.clone(),
      scope: validated.scope.clone(),
      resource: validated.resource.clone(),
      code_challenge: validated.code_challenge.clone(),
      code_challenge_method: "S256".to_owned(),
      expires_at: now
        + Duration::from_std(self.config.authorization_code_ttl)
          .unwrap_or(Duration::minutes(5)),
      consumed_at: None,
      created_at: now,
    };
    self
      .store
      .create_authorization_code(authorization_code)
      .await
      .map_err(|error| self.map_store_error(error))?;
    let redirect_to = build_redirect_uri(
      &validated.redirect_uri,
      &[("code", &code), ("state", &validated.state)],
    )?;
    tracing::info!(
      target: "outpost::audit",
      event = "oauth.authorization_approved",
      account_id = %validated.account.id,
      client_id = %validated.client.id,
      scope = %validated.scope,
      "authorization request approved"
    );
    Ok(AuthorizationRedirect { redirect_to })
  }

  pub async fn exchange_authorization_code(
    &self,
    client_id: &str,
    code: &str,
    redirect_uri: &str,
    code_verifier: &str,
  ) -> Result<TokenResponse, AuthError> {
    let client_id = parse_client_id(client_id)?;
    let _client = self.find_client_or_invalid(client_id).await?;
    if redirect_uri.trim().is_empty() || code.trim().is_empty() {
      return Err(AuthError::InvalidRequest {
        message: "code and redirect_uri are required".to_owned(),
      });
    }
    let now = self.now();
    let code_hash = sha256_hex(code);
    let stored = self
      .store
      .find_authorization_code_by_hash(&code_hash)
      .await
      .map_err(|error| self.map_store_error(error))?
      .ok_or_else(|| AuthError::InvalidGrant {
        message: "authorization code is invalid or already used".to_owned(),
      })?;
    if stored.consumed_at.is_some() {
      return Err(AuthError::InvalidGrant {
        message: "authorization code has already been used".to_owned(),
      });
    }
    if stored.client_id != client_id {
      return Err(AuthError::InvalidGrant {
        message: "authorization code was issued to a different client"
          .to_owned(),
      });
    }
    if stored.expires_at <= now {
      return Err(AuthError::InvalidGrant {
        message: "authorization code has expired".to_owned(),
      });
    }
    if stored.redirect_uri != redirect_uri {
      return Err(AuthError::InvalidGrant {
        message: "redirect_uri does not match the authorization request"
          .to_owned(),
      });
    }
    if stored.code_challenge_method != "S256"
      || !verify_pkce_s256(code_verifier, &stored.code_challenge)
    {
      return Err(AuthError::InvalidGrant {
        message: "PKCE verification failed".to_owned(),
      });
    }
    let family_id = new_id();
    let (access_token, access_record, _) = self.build_access_token(
      stored.account_id,
      client_id,
      &stored.scope,
      &stored.resource,
      Some(family_id),
      now,
    )?;
    let refresh_token_value = random_token();
    let refresh_token = RefreshToken {
      id: new_id(),
      family_id,
      token_hash: sha256_hex(&refresh_token_value),
      account_id: stored.account_id,
      client_id,
      scope: stored.scope.clone(),
      resource: stored.resource.clone(),
      expires_at: now
        + Duration::from_std(self.config.refresh_token_ttl)
          .unwrap_or(Duration::days(30)),
      revoked_at: None,
      replaced_by_id: None,
      created_at: now,
    };
    let exchanged = self
      .store
      .exchange_authorization_code(
        &code_hash,
        access_record,
        refresh_token,
        now,
      )
      .await
      .map_err(|error| self.map_store_error(error))?;
    if !exchanged {
      return Err(AuthError::InvalidGrant {
        message: "authorization code is invalid, expired, or already used"
          .to_owned(),
      });
    }
    tracing::info!(
      target: "outpost::audit",
      event = "oauth.tokens_issued",
      account_id = %stored.account_id,
      client_id = %client_id,
      grant_type = "authorization_code",
      "OAuth tokens issued"
    );
    Ok(TokenResponse {
      access_token,
      token_type: "Bearer".to_owned(),
      expires_in: self.config.access_token_ttl.as_secs() as i64,
      refresh_token: Some(refresh_token_value),
      scope: stored.scope,
    })
  }

  pub async fn exchange_refresh_token(
    &self,
    client_id: &str,
    refresh_token: &str,
    scope: Option<&str>,
  ) -> Result<TokenResponse, AuthError> {
    let client_id = parse_client_id(client_id)?;
    self.find_client_or_invalid(client_id).await?;
    let now = self.now();
    let token_hash = sha256_hex(refresh_token);
    let stored = self
      .store
      .find_refresh_token_by_hash(&token_hash)
      .await
      .map_err(|error| self.map_store_error(error))?
      .ok_or_else(|| AuthError::InvalidGrant {
        message: "refresh token is invalid".to_owned(),
      })?;
    if stored.client_id != client_id {
      return Err(AuthError::InvalidGrant {
        message: "refresh token was issued to a different client".to_owned(),
      });
    }
    if stored.revoked_at.is_some() {
      if stored.replaced_by_id.is_some() {
        self
          .store
          .revoke_oauth_token_family(stored.family_id, now)
          .await
          .map_err(|error| self.map_store_error(error))?;
        tracing::warn!(
          target: "outpost::audit",
          event = "oauth.refresh_token_reuse_detected",
          account_id = %stored.account_id,
          client_id = %client_id,
          "refresh token reuse detected; token family revoked"
        );
      }
      return Err(AuthError::InvalidGrant {
        message: "refresh token has been revoked".to_owned(),
      });
    }
    if stored.expires_at <= now {
      return Err(AuthError::InvalidGrant {
        message: "refresh token has expired".to_owned(),
      });
    }
    let effective_scope = match scope.filter(|value| !value.trim().is_empty()) {
      Some(requested) => {
        let requested_scopes = parse_scope_list(requested)?;
        let stored_scopes = parse_scope_list(&stored.scope)?;
        if requested_scopes
          .iter()
          .any(|scope| !stored_scopes.contains(scope))
        {
          return Err(AuthError::InvalidScope {
            message: "requested scope exceeds the original grant".to_owned(),
          });
        }
        requested_scopes.join(" ")
      }
      None => stored.scope.clone(),
    };
    let replacement_value = random_token();
    let replacement = RefreshToken {
      id: new_id(),
      family_id: stored.family_id,
      token_hash: sha256_hex(&replacement_value),
      account_id: stored.account_id,
      client_id,
      scope: effective_scope.clone(),
      resource: stored.resource.clone(),
      expires_at: now
        + Duration::from_std(self.config.refresh_token_ttl)
          .unwrap_or(Duration::days(30)),
      revoked_at: None,
      replaced_by_id: None,
      created_at: now,
    };
    let (access_token, access_record, _) = self.build_access_token(
      stored.account_id,
      client_id,
      &effective_scope,
      &stored.resource,
      Some(stored.family_id),
      now,
    )?;
    let rotated = self
      .store
      .rotate_refresh_token(stored.id, replacement, access_record, now)
      .await
      .map_err(|error| self.map_store_error(error))?;
    if !rotated {
      // The store revoked the family atomically with the failed rotation.
      tracing::warn!(
        target: "outpost::audit",
        event = "oauth.refresh_token_reuse_detected",
        account_id = %stored.account_id,
        client_id = %client_id,
        "concurrent refresh token reuse detected; token family revoked"
      );
      return Err(AuthError::InvalidGrant {
        message: "refresh token has already been used".to_owned(),
      });
    }
    tracing::info!(
      target: "outpost::audit",
      event = "oauth.tokens_refreshed",
      account_id = %stored.account_id,
      client_id = %client_id,
      "OAuth tokens refreshed"
    );
    Ok(TokenResponse {
      access_token,
      token_type: "Bearer".to_owned(),
      expires_in: self.config.access_token_ttl.as_secs() as i64,
      refresh_token: Some(replacement_value),
      scope: effective_scope,
    })
  }

  pub async fn revoke_token(
    &self,
    client_id: Option<&str>,
    token: &str,
    _token_type_hint: Option<&str>,
  ) -> Result<(), AuthError> {
    let client_id = match client_id {
      Some(value) if !value.trim().is_empty() => Some(parse_client_id(value)?),
      _ => None,
    };
    let now = self.now();
    let token_hash = sha256_hex(token);
    if let Some(stored) = self
      .store
      .find_refresh_token_by_hash(&token_hash)
      .await
      .map_err(|error| self.map_store_error(error))?
    {
      if client_id.is_none_or(|id| id == stored.client_id) {
        self
          .store
          .revoke_oauth_token_family(stored.family_id, now)
          .await
          .map_err(|error| self.map_store_error(error))?;
        tracing::info!(
          target: "outpost::audit",
          event = "oauth.token_revoked",
          account_id = %stored.account_id,
          client_id = %stored.client_id,
          "OAuth refresh token revoked"
        );
      }
      return Ok(());
    }
    if let Ok(claims) = self.signer.verify(token, now)
      && let Ok(jti) = Uuid::parse_str(&claims.jti)
      && client_id.is_none_or(|id| id.to_string() == claims.client_id)
    {
      self
        .store
        .revoke_access_token(jti, now)
        .await
        .map_err(|error| self.map_store_error(error))?;
      tracing::info!(
        target: "outpost::audit",
        event = "oauth.token_revoked",
        account_id = %claims.sub,
        client_id = %claims.client_id,
        "OAuth access token revoked"
      );
    }
    Ok(())
  }

  pub async fn validate_access_token(
    &self,
    token: &str,
  ) -> Result<ResourcePrincipal, AuthError> {
    let now = self.now();
    let claims = self.signer.verify(token, now)?;
    let jti =
      Uuid::parse_str(&claims.jti).map_err(|_| AuthError::InvalidToken)?;
    let account_id =
      Uuid::parse_str(&claims.sub).map_err(|_| AuthError::InvalidToken)?;
    let client_id = Uuid::parse_str(&claims.client_id)
      .map_err(|_| AuthError::InvalidToken)?;
    let stored = self
      .store
      .find_access_token_by_jti(jti)
      .await
      .map_err(|error| self.map_store_error(error))?
      .ok_or(AuthError::InvalidToken)?;
    if stored.revoked_at.is_some()
      || stored.expires_at <= now
      || stored.account_id != account_id
      || stored.client_id != client_id
      || stored.scope != claims.scope
      || stored.resource != claims.aud
      || stored.resource != self.config.resource_url
    {
      return Err(AuthError::InvalidToken);
    }
    Ok(ResourcePrincipal {
      account_id,
      client_id,
      scope: stored.scope,
      resource: stored.resource,
      jti,
      expires_at: stored.expires_at,
    })
  }

  async fn find_client_or_invalid(
    &self,
    client_id: Uuid,
  ) -> Result<OAuthClient, AuthError> {
    self
      .store
      .find_oauth_client(client_id)
      .await
      .map_err(|error| self.map_store_error(error))?
      .ok_or(AuthError::InvalidClient)
  }

  fn build_access_token(
    &self,
    account_id: Uuid,
    client_id: Uuid,
    scope: &str,
    resource: &str,
    family_id: Option<Uuid>,
    now: DateTime<Utc>,
  ) -> Result<(String, AccessTokenRecord, DateTime<Utc>), AuthError> {
    let jti = new_id();
    let expires_at = now
      + Duration::from_std(self.config.access_token_ttl)
        .unwrap_or(Duration::minutes(15));
    let claims = AccessTokenClaims {
      iss: self.config.public_url.clone(),
      sub: account_id.to_string(),
      aud: resource.to_owned(),
      client_id: client_id.to_string(),
      scope: scope.to_owned(),
      iat: now.timestamp(),
      exp: expires_at.timestamp(),
      jti: jti.to_string(),
    };
    let token = self.signer.sign(&claims)?;
    let record = AccessTokenRecord {
      jti,
      family_id,
      account_id,
      client_id,
      scope: scope.to_owned(),
      resource: resource.to_owned(),
      expires_at,
      revoked_at: None,
      created_at: now,
    };
    Ok((token, record, expires_at))
  }

  pub async fn register_device(
    &self,
    session_token: &str,
    name: &str,
    public_key: &str,
  ) -> Result<Device, AuthError> {
    let account = self.authenticate_session(session_token).await?;
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 {
      return Err(AuthError::validation(
        "name",
        "device name must be between 1 and 100 characters",
      ));
    }
    let public_key = normalize_device_public_key(public_key)?;
    let now = self.now();
    let device = Device {
      id: new_id(),
      account_id: account.id,
      name: name.to_owned(),
      public_key,
      status: DeviceStatus::Active,
      created_at: now,
      updated_at: now,
      revoked_at: None,
    };
    self
      .store
      .create_device(device.clone())
      .await
      .map_err(|error| self.map_store_error(error))?;
    tracing::info!(
      target: "outpost::audit",
      event = "device.registered",
      account_id = %account.id,
      device_id = %device.id,
      "device registered"
    );
    Ok(device)
  }

  pub async fn list_devices(
    &self,
    session_token: &str,
  ) -> Result<Vec<Device>, AuthError> {
    let account = self.authenticate_session(session_token).await?;
    self
      .store
      .list_devices_by_account(account.id)
      .await
      .map_err(|error| self.map_store_error(error))
  }

  pub async fn revoke_device(
    &self,
    session_token: &str,
    device_id: Uuid,
  ) -> Result<(), AuthError> {
    let account = self.authenticate_session(session_token).await?;
    let revoked = self
      .store
      .revoke_device(device_id, account.id, self.now())
      .await
      .map_err(|error| self.map_store_error(error))?;
    if !revoked {
      return Err(AuthError::NotFound);
    }
    tracing::info!(
      target: "outpost::audit",
      event = "device.revoked",
      account_id = %account.id,
      device_id = %device_id,
      "device revoked"
    );
    Ok(())
  }

  pub async fn authenticate_device(
    &self,
    device_id: &str,
    challenge_id: &str,
    challenge: &str,
    signature: &str,
  ) -> Result<Device, AuthError> {
    let device_uuid = Uuid::parse_str(device_id)
      .map_err(|_| AuthError::DeviceAuthenticationFailed)?;
    let device = self
      .store
      .find_device_by_id(device_uuid)
      .await
      .map_err(|error| self.map_store_error(error))?
      .ok_or(AuthError::DeviceAuthenticationFailed)?;
    if !device.is_active() {
      return Err(AuthError::DeviceRevoked);
    }
    let key_bytes = URL_SAFE_NO_PAD
      .decode(&device.public_key)
      .map_err(|_| AuthError::Internal)?;
    let key_array: [u8; 32] =
      key_bytes.try_into().map_err(|_| AuthError::Internal)?;
    let verifying_key =
      VerifyingKey::from_bytes(&key_array).map_err(|_| AuthError::Internal)?;
    let signature_bytes = URL_SAFE_NO_PAD
      .decode(signature)
      .map_err(|_| AuthError::DeviceAuthenticationFailed)?;
    let signature = Signature::from_slice(&signature_bytes)
      .map_err(|_| AuthError::DeviceAuthenticationFailed)?;
    let message = device_auth_message(challenge_id, device_id, challenge);
    verifying_key
      .verify_strict(message.as_bytes(), &signature)
      .map_err(|_| AuthError::DeviceAuthenticationFailed)?;
    tracing::info!(
      target: "outpost::audit",
      event = "device.authenticated",
      account_id = %device.account_id,
      device_id = %device.id,
      "device authenticated"
    );
    Ok(device)
  }

  fn validate_scope(
    &self,
    requested: Option<&str>,
  ) -> Result<String, AuthError> {
    let scopes = match requested.filter(|value| !value.trim().is_empty()) {
      Some(value) => parse_scope_list(value)?,
      None => vec![self.config.default_scope.clone()],
    };
    if scopes
      .iter()
      .any(|scope| !self.config.scopes.contains(scope))
    {
      return Err(AuthError::InvalidScope {
        message: "requested scope is not supported".to_owned(),
      });
    }
    Ok(scopes.join(" "))
  }
}

pub fn device_auth_message(
  challenge_id: &str,
  device_id: &str,
  challenge: &str,
) -> String {
  format!("{DEVICE_AUTH_PREFIX}\n{challenge_id}\n{device_id}\n{challenge}")
}

fn parse_client_id(client_id: &str) -> Result<Uuid, AuthError> {
  if !is_uuid_v7(client_id) {
    return Err(AuthError::InvalidClient);
  }
  Uuid::parse_str(client_id).map_err(|_| AuthError::InvalidClient)
}

fn parse_scope_list(value: &str) -> Result<Vec<String>, AuthError> {
  let mut scopes = Vec::new();
  for scope in value.split_whitespace() {
    if !crate::config::is_valid_scope(scope) {
      return Err(AuthError::InvalidScope {
        message: "scope contains an invalid identifier".to_owned(),
      });
    }
    if !scopes.iter().any(|existing| existing == scope) {
      scopes.push(scope.to_owned());
    }
  }
  if scopes.is_empty() {
    return Err(AuthError::InvalidScope {
      message: "scope must contain at least one identifier".to_owned(),
    });
  }
  Ok(scopes)
}

fn validate_redirect_uri(value: &str) -> Result<(), AuthError> {
  let trimmed = value.trim();
  let url = Url::parse(trimmed).map_err(|_| {
    AuthError::validation("redirect_uris", "redirect URI is invalid")
  })?;
  if url.fragment().is_some() {
    return Err(AuthError::validation(
      "redirect_uris",
      "redirect URI must not contain a fragment",
    ));
  }
  if !url.username().is_empty() || url.password().is_some() {
    return Err(AuthError::validation(
      "redirect_uris",
      "redirect URI must not contain credentials",
    ));
  }
  let Some(host) = url.host_str() else {
    return Err(AuthError::validation(
      "redirect_uris",
      "redirect URI must include a host",
    ));
  };
  let is_loopback = host.eq_ignore_ascii_case("localhost")
    || host
      .parse::<std::net::IpAddr>()
      .is_ok_and(|ip| ip.is_loopback());
  match url.scheme() {
    "https" => Ok(()),
    "http" if is_loopback => Ok(()),
    "http" => Err(AuthError::validation(
      "redirect_uris",
      "http redirect URIs are only allowed for loopback hosts",
    )),
    _ => Err(AuthError::validation(
      "redirect_uris",
      "redirect URI must use https or loopback http",
    )),
  }
}

fn build_redirect_uri(
  redirect_uri: &str,
  params: &[(&str, &str)],
) -> Result<String, AuthError> {
  let mut url =
    Url::parse(redirect_uri).map_err(|_| AuthError::InvalidRequest {
      message: "redirect_uri is invalid".to_owned(),
    })?;
  {
    let mut query = url.query_pairs_mut();
    for (name, value) in params {
      query.append_pair(name, value);
    }
  }
  Ok(url.to_string())
}

fn normalize_device_public_key(public_key: &str) -> Result<String, AuthError> {
  let decoded = URL_SAFE_NO_PAD.decode(public_key.trim()).map_err(|_| {
    AuthError::validation(
      "public_key",
      "public_key must be a base64url-encoded Ed25519 public key",
    )
  })?;
  let key_bytes: [u8; 32] = decoded.try_into().map_err(|_| {
    AuthError::validation(
      "public_key",
      "public_key must be 32 bytes for Ed25519",
    )
  })?;
  VerifyingKey::from_bytes(&key_bytes).map_err(|_| {
    AuthError::validation(
      "public_key",
      "public_key is not a valid Ed25519 public key",
    )
  })?;
  Ok(URL_SAFE_NO_PAD.encode(key_bytes))
}

#[cfg(test)]
mod tests {
  use std::{sync::Arc, time::Duration as StdDuration};

  use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
  use chrono::{Duration, TimeZone, Utc};
  use ed25519_dalek::{Signer, SigningKey};
  use secrecy::SecretString;
  use sha2::{Digest, Sha256};
  use url::Url;

  use super::*;
  use crate::auth::{
    clock::{SharedClock, TestClock},
    memory_store::MemoryAuthStore,
    tokens::random_bytes,
  };

  fn config() -> AuthConfig {
    AuthConfig {
      token_signing_key: SecretString::new(
        "0123456789abcdef0123456789abcdef0123456789abcdef".into(),
      ),
      public_url: "https://outpost.example.com".to_owned(),
      resource_url: "https://outpost.example.com/mcp".to_owned(),
      scopes: vec!["outpost:read".to_owned(), "outpost:operate".to_owned()],
      default_scope: "outpost:read".to_owned(),
      access_token_ttl: StdDuration::from_secs(900),
      refresh_token_ttl: StdDuration::from_secs(2_592_000),
      authorization_code_ttl: StdDuration::from_secs(300),
      session_ttl: StdDuration::from_secs(43_200),
      device_auth_timeout: StdDuration::from_secs(30),
    }
  }

  fn service() -> (Arc<AuthService>, Arc<TestClock>) {
    let now = Utc.with_ymd_and_hms(2026, 12, 15, 12, 0, 0).unwrap();
    let clock = Arc::new(TestClock::new(now));
    let shared: SharedClock = clock.clone();
    let store = Arc::new(MemoryAuthStore::new());
    (Arc::new(AuthService::new(store, config(), shared)), clock)
  }

  const PASSWORD: &str = "correct horse battery staple";

  fn pkce_pair() -> (String, String) {
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".to_owned();
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    (verifier, challenge)
  }

  fn authorize_request(
    service: &AuthService,
    client_id: Uuid,
  ) -> AuthorizationRequest {
    let (_, challenge) = pkce_pair();
    AuthorizationRequest {
      response_type: "code".to_owned(),
      client_id: client_id.to_string(),
      redirect_uri: "http://127.0.0.1:33418/callback".to_owned(),
      scope: Some("outpost:read".to_owned()),
      state: "transaction-state".to_owned(),
      resource: Some(service.config().resource_url.clone()),
      code_challenge: challenge,
      code_challenge_method: "S256".to_owned(),
    }
  }

  async fn register_and_login(service: &AuthService) -> LoginResult {
    service
      .register("Person@Example.com", PASSWORD)
      .await
      .unwrap();
    service.login("person@example.com", PASSWORD).await.unwrap()
  }

  #[tokio::test]
  async fn account_registration_login_and_session_lifecycle() {
    let (service, clock) = service();
    let account = service
      .register("  Person@Example.COM ", PASSWORD)
      .await
      .unwrap();
    assert_eq!(account.email, "person@example.com");
    assert_eq!(
      service
        .register("person@example.com", PASSWORD)
        .await
        .unwrap_err(),
      AuthError::Conflict {
        message: "an account with this email already exists".to_owned()
      }
    );
    assert_eq!(
      service
        .login("person@example.com", "wrong password value")
        .await
        .unwrap_err(),
      AuthError::InvalidCredentials
    );
    let login = service.login("person@example.com", PASSWORD).await.unwrap();
    assert_eq!(login.account.id, account.id);
    let authenticated =
      service.authenticate_session(&login.token).await.unwrap();
    assert_eq!(authenticated.id, account.id);

    clock.advance(Duration::seconds(43_201));
    assert_eq!(
      service
        .authenticate_session(&login.token)
        .await
        .unwrap_err(),
      AuthError::Unauthenticated
    );

    let login = service.login("person@example.com", PASSWORD).await.unwrap();
    service.logout(&login.token).await.unwrap();
    assert_eq!(
      service
        .authenticate_session(&login.token)
        .await
        .unwrap_err(),
      AuthError::Unauthenticated
    );
  }

  #[tokio::test]
  async fn password_change_revokes_existing_sessions() {
    let (service, _clock) = service();
    let login = register_and_login(&service).await;
    assert_eq!(
      service
        .change_password(
          &login.token,
          "wrong password value",
          "another long password"
        )
        .await
        .unwrap_err(),
      AuthError::InvalidCredentials
    );
    service
      .change_password(&login.token, PASSWORD, "another long password")
      .await
      .unwrap();
    assert_eq!(
      service
        .authenticate_session(&login.token)
        .await
        .unwrap_err(),
      AuthError::Unauthenticated
    );
    assert_eq!(
      service
        .login("person@example.com", PASSWORD)
        .await
        .unwrap_err(),
      AuthError::InvalidCredentials
    );
    assert!(
      service
        .login("person@example.com", "another long password")
        .await
        .is_ok()
    );
  }

  #[tokio::test]
  async fn oauth_client_registration_validates_redirect_uris() {
    let (service, _clock) = service();
    for invalid in [
      "http://example.com/callback",
      "javascript:alert(1)",
      "http://127.0.0.1/callback#fragment",
      "not a uri",
    ] {
      assert!(
        service
          .register_oauth_client("Client", &[invalid.to_owned()])
          .await
          .is_err(),
        "{invalid}"
      );
    }
    let client = service
      .register_oauth_client(
        "Test Client",
        &[
          "http://127.0.0.1:33418/callback".to_owned(),
          "https://client.example.com/callback".to_owned(),
        ],
      )
      .await
      .unwrap();
    assert!(is_uuid_v7(&client.id.to_string()));
    assert_eq!(client.redirect_uris.len(), 2);
  }

  #[tokio::test]
  async fn oauth_authorization_code_flow_and_token_lifecycle() {
    let (service, _clock) = service();
    let login = register_and_login(&service).await;
    let client = service
      .register_oauth_client(
        "Test Client",
        &["http://127.0.0.1:33418/callback".to_owned()],
      )
      .await
      .unwrap();
    let request = authorize_request(&service, client.id);
    let validated = service
      .validate_authorization_request(&login.token, &request)
      .await
      .unwrap();
    assert_eq!(validated.scope, "outpost:read");

    let denied = service
      .decide_authorization(&login.token, &request, false)
      .await
      .unwrap();
    assert!(denied.redirect_to.contains("error=access_denied"));

    let approved = service
      .decide_authorization(&login.token, &request, true)
      .await
      .unwrap();
    let redirect = Url::parse(&approved.redirect_to).unwrap();
    let params: std::collections::HashMap<String, String> =
      redirect.query_pairs().into_owned().collect();
    assert_eq!(
      params.get("state").map(String::as_str),
      Some("transaction-state")
    );
    let code = params.get("code").unwrap().clone();
    let (verifier, _) = pkce_pair();
    let tokens = service
      .exchange_authorization_code(
        &client.id.to_string(),
        &code,
        "http://127.0.0.1:33418/callback",
        &verifier,
      )
      .await
      .unwrap();
    assert_eq!(tokens.token_type, "Bearer");
    assert_eq!(tokens.scope, "outpost:read");
    let principal = service
      .validate_access_token(&tokens.access_token)
      .await
      .unwrap();
    assert_eq!(principal.account_id, login.account.id);
    assert_eq!(principal.client_id, client.id);

    assert_eq!(
      service
        .exchange_authorization_code(
          &client.id.to_string(),
          &code,
          "http://127.0.0.1:33418/callback",
          &verifier,
        )
        .await
        .unwrap_err(),
      AuthError::InvalidGrant {
        message: "authorization code has already been used".to_owned()
      }
    );

    let refreshed = service
      .exchange_refresh_token(
        &client.id.to_string(),
        tokens.refresh_token.as_deref().unwrap(),
        Some("outpost:read"),
      )
      .await
      .unwrap();
    let new_refresh = refreshed.refresh_token.clone().unwrap();
    assert_eq!(
      service
        .exchange_refresh_token(
          &client.id.to_string(),
          tokens.refresh_token.as_deref().unwrap(),
          None,
        )
        .await
        .unwrap_err(),
      AuthError::InvalidGrant {
        message: "refresh token has been revoked".to_owned()
      }
    );
    assert_eq!(
      service
        .exchange_refresh_token(&client.id.to_string(), &new_refresh, None)
        .await
        .unwrap_err(),
      AuthError::InvalidGrant {
        message: "refresh token has been revoked".to_owned()
      }
    );
    assert_eq!(
      service
        .validate_access_token(&refreshed.access_token)
        .await
        .unwrap_err(),
      AuthError::InvalidToken
    );

    let fresh = service
      .exchange_authorization_code(
        &client.id.to_string(),
        &Url::parse(
          &service
            .decide_authorization(&login.token, &request, true)
            .await
            .unwrap()
            .redirect_to,
        )
        .unwrap()
        .query_pairs()
        .find(|(key, _)| key == "code")
        .unwrap()
        .1,
        "http://127.0.0.1:33418/callback",
        &verifier,
      )
      .await
      .unwrap();
    service
      .revoke_token(
        Some(&client.id.to_string()),
        &fresh.access_token,
        Some("access_token"),
      )
      .await
      .unwrap();
    assert_eq!(
      service
        .validate_access_token(&fresh.access_token)
        .await
        .unwrap_err(),
      AuthError::InvalidToken
    );
  }

  #[tokio::test]
  async fn oauth_pkce_wrong_verifier_and_validation_failures() {
    let (service, _clock) = service();
    let login = register_and_login(&service).await;
    let client = service
      .register_oauth_client(
        "Test Client",
        &["http://127.0.0.1:33418/callback".to_owned()],
      )
      .await
      .unwrap();
    let request = authorize_request(&service, client.id);
    let approved = service
      .decide_authorization(&login.token, &request, true)
      .await
      .unwrap();
    let code = Url::parse(&approved.redirect_to)
      .unwrap()
      .query_pairs()
      .find(|(key, _)| key == "code")
      .unwrap()
      .1
      .into_owned();
    assert_eq!(
      service
        .exchange_authorization_code(
          &client.id.to_string(),
          &code,
          "http://127.0.0.1:33418/callback",
          "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXl",
        )
        .await
        .unwrap_err(),
      AuthError::InvalidGrant {
        message: "PKCE verification failed".to_owned()
      }
    );

    let mut bad_scope = authorize_request(&service, client.id);
    bad_scope.scope = Some("admin".to_owned());
    assert!(matches!(
      service
        .validate_authorization_request(&login.token, &bad_scope)
        .await
        .unwrap_err(),
      AuthError::InvalidScope { .. }
    ));
    let mut bad_resource = authorize_request(&service, client.id);
    bad_resource.resource = Some("https://other.example.com/mcp".to_owned());
    assert!(matches!(
      service
        .validate_authorization_request(&login.token, &bad_resource)
        .await
        .unwrap_err(),
      AuthError::InvalidRequest { .. }
    ));
    let mut bad_method = authorize_request(&service, client.id);
    bad_method.code_challenge_method = "plain".to_owned();
    assert!(matches!(
      service
        .validate_authorization_request(&login.token, &bad_method)
        .await
        .unwrap_err(),
      AuthError::Validation { .. }
    ));
  }

  #[tokio::test]
  async fn device_registration_signature_verification_and_revocation() {
    let (service, _clock) = service();
    let login = register_and_login(&service).await;
    let signing_key = SigningKey::from_bytes(&[7_u8; 32]);
    let public_key =
      URL_SAFE_NO_PAD.encode(signing_key.verifying_key().to_bytes());
    let device = service
      .register_device(&login.token, "Workstation", &public_key)
      .await
      .unwrap();
    assert_eq!(service.list_devices(&login.token).await.unwrap().len(), 1);
    assert!(
      service
        .register_device(&login.token, "Bad", "not-a-key")
        .await
        .is_err()
    );

    let challenge_id = new_id().to_string();
    let challenge = URL_SAFE_NO_PAD.encode(random_bytes::<32>());
    let message =
      device_auth_message(&challenge_id, &device.id.to_string(), &challenge);
    let signature = signing_key.sign(message.as_bytes());
    let signature = URL_SAFE_NO_PAD.encode(signature.to_bytes());
    let authenticated = service
      .authenticate_device(
        &device.id.to_string(),
        &challenge_id,
        &challenge,
        &signature,
      )
      .await
      .unwrap();
    assert_eq!(authenticated.id, device.id);
    assert_eq!(
      service
        .authenticate_device(
          &device.id.to_string(),
          &challenge_id,
          &challenge,
          &URL_SAFE_NO_PAD.encode([0_u8; 64]),
        )
        .await
        .unwrap_err(),
      AuthError::DeviceAuthenticationFailed
    );

    service
      .revoke_device(&login.token, device.id)
      .await
      .unwrap();
    assert_eq!(
      service
        .authenticate_device(
          &device.id.to_string(),
          &challenge_id,
          &challenge,
          &signature,
        )
        .await
        .unwrap_err(),
      AuthError::DeviceRevoked
    );
  }
}
