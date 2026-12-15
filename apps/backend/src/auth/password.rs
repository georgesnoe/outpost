use std::sync::OnceLock;

use argon2::{
  Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
  password_hash::SaltString,
};
use rand::{RngCore, rngs::OsRng};

use crate::error::AuthError;

const MIN_PASSWORD_CHARS: usize = 12;
const MAX_PASSWORD_BYTES: usize = 1024;

pub fn validate_password(password: &str) -> Result<(), AuthError> {
  if password.chars().count() < MIN_PASSWORD_CHARS {
    return Err(AuthError::validation(
      "password",
      format!("password must be at least {MIN_PASSWORD_CHARS} characters"),
    ));
  }
  if password.len() > MAX_PASSWORD_BYTES {
    return Err(AuthError::validation("password", "password is too long"));
  }
  Ok(())
}

pub async fn hash_password(password: String) -> Result<String, AuthError> {
  tokio::task::spawn_blocking(move || hash_password_blocking(&password))
    .await
    .map_err(|error| {
      tracing::error!(
        target: "outpost::technical",
        error = %error,
        "password hashing task failed"
      );
      AuthError::Internal
    })?
}

pub async fn verify_password(
  password: String,
  password_hash: String,
) -> Result<bool, AuthError> {
  tokio::task::spawn_blocking(move || {
    verify_password_blocking(&password, &password_hash)
  })
  .await
  .map_err(|error| {
    tracing::error!(
      target: "outpost::technical",
      error = %error,
      "password verification task failed"
    );
    AuthError::Internal
  })?
}

/// Performs a password verification against a dummy hash so unknown accounts
/// cost roughly the same as known accounts.
pub async fn verify_dummy_password(password: String) -> Result<(), AuthError> {
  let hash = dummy_hash().to_owned();
  let _ = verify_password(password, hash).await?;
  Ok(())
}

fn dummy_hash() -> &'static str {
  static DUMMY_HASH: OnceLock<String> = OnceLock::new();
  DUMMY_HASH.get_or_init(|| {
    hash_password_blocking("outpost-dummy-password-value")
      .expect("dummy password hash is valid")
  })
}

fn hash_password_blocking(password: &str) -> Result<String, AuthError> {
  let mut salt_bytes = [0_u8; 16];
  OsRng.fill_bytes(&mut salt_bytes);
  let salt = SaltString::encode_b64(&salt_bytes).map_err(|error| {
    tracing::error!(
      target: "outpost::technical",
      error = %error,
      "failed to encode password salt"
    );
    AuthError::Internal
  })?;
  Argon2::default()
    .hash_password(password.as_bytes(), &salt)
    .map(|hash| hash.to_string())
    .map_err(|error| {
      tracing::error!(
        target: "outpost::technical",
        error = %error,
        "failed to hash password"
      );
      AuthError::Internal
    })
}

fn verify_password_blocking(
  password: &str,
  password_hash: &str,
) -> Result<bool, AuthError> {
  let parsed = PasswordHash::new(password_hash).map_err(|error| {
    tracing::error!(
      target: "outpost::technical",
      error = %error,
      "stored password hash is invalid"
    );
    AuthError::Internal
  })?;
  Ok(
    Argon2::default()
      .verify_password(password.as_bytes(), &parsed)
      .is_ok(),
  )
}

#[cfg(test)]
mod tests {
  use super::*;

  #[tokio::test]
  async fn passwords_are_salted_and_verifiable() {
    let password = "correct horse battery staple".to_owned();
    let first = hash_password(password.clone()).await.unwrap();
    let second = hash_password(password.clone()).await.unwrap();
    assert_ne!(first, second);
    assert!(!first.contains(&password));
    assert!(
      verify_password(password.clone(), first.clone())
        .await
        .unwrap()
    );
    assert!(
      !verify_password("wrong password value".to_owned(), first)
        .await
        .unwrap()
    );
  }

  #[tokio::test]
  async fn invalid_stored_hash_is_internal_error() {
    let result =
      verify_password("anything".to_owned(), "not-a-phc-string".to_owned())
        .await;
    assert_eq!(result.unwrap_err(), AuthError::Internal);
  }

  #[test]
  fn password_policy_is_enforced() {
    assert!(validate_password("short").is_err());
    assert!(validate_password("long enough password").is_ok());
  }
}
