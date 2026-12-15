use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::{auth::identifiers::is_uuid_v7, error::AuthError};

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccessTokenClaims {
  pub iss: String,
  pub sub: String,
  pub aud: String,
  pub client_id: String,
  pub scope: String,
  pub iat: i64,
  pub exp: i64,
  pub jti: String,
}

#[derive(Serialize, Deserialize)]
struct JwtHeader {
  alg: String,
  typ: String,
}

#[derive(Clone)]
pub struct TokenSigner {
  key: Vec<u8>,
  issuer: String,
  audience: String,
}

impl TokenSigner {
  pub fn new(key: Vec<u8>, issuer: String, audience: String) -> Self {
    Self {
      key,
      issuer,
      audience,
    }
  }

  pub fn sign(&self, claims: &AccessTokenClaims) -> Result<String, AuthError> {
    let header = URL_SAFE_NO_PAD.encode(
      serde_json::to_vec(&JwtHeader {
        alg: "HS256".to_owned(),
        typ: "JWT".to_owned(),
      })
      .map_err(|error| {
        tracing::error!(
          target: "outpost::technical",
          error = %error,
          "failed to serialize token header"
        );
        AuthError::Internal
      })?,
    );
    let payload =
      URL_SAFE_NO_PAD.encode(serde_json::to_vec(claims).map_err(|error| {
        tracing::error!(
          target: "outpost::technical",
          error = %error,
          "failed to serialize token claims"
        );
        AuthError::Internal
      })?);
    let signing_input = format!("{header}.{payload}");
    let mut mac = HmacSha256::new_from_slice(&self.key).map_err(|error| {
      tracing::error!(
        target: "outpost::technical",
        error = %error,
        "failed to initialize token signing key"
      );
      AuthError::Internal
    })?;
    mac.update(signing_input.as_bytes());
    let signature = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Ok(format!("{signing_input}.{signature}"))
  }

  pub fn verify(
    &self,
    token: &str,
    now: DateTime<Utc>,
  ) -> Result<AccessTokenClaims, AuthError> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
      return Err(AuthError::InvalidToken);
    }
    let header_bytes = URL_SAFE_NO_PAD
      .decode(parts[0])
      .map_err(|_| AuthError::InvalidToken)?;
    let header: JwtHeader = serde_json::from_slice(&header_bytes)
      .map_err(|_| AuthError::InvalidToken)?;
    if header.alg != "HS256" || header.typ != "JWT" {
      return Err(AuthError::InvalidToken);
    }
    let signature = URL_SAFE_NO_PAD
      .decode(parts[2])
      .map_err(|_| AuthError::InvalidToken)?;
    let signing_input = format!("{}.{}", parts[0], parts[1]);
    let mut mac = HmacSha256::new_from_slice(&self.key)
      .map_err(|_| AuthError::InvalidToken)?;
    mac.update(signing_input.as_bytes());
    mac
      .verify_slice(&signature)
      .map_err(|_| AuthError::InvalidToken)?;

    let payload_bytes = URL_SAFE_NO_PAD
      .decode(parts[1])
      .map_err(|_| AuthError::InvalidToken)?;
    let claims: AccessTokenClaims = serde_json::from_slice(&payload_bytes)
      .map_err(|_| AuthError::InvalidToken)?;
    if claims.iss != self.issuer
      || claims.aud != self.audience
      || now.timestamp() >= claims.exp
      || claims.iat > now.timestamp() + 60
      || !is_uuid_v7(&claims.jti)
      || !is_uuid_v7(&claims.sub)
      || !is_uuid_v7(&claims.client_id)
      || claims.scope.trim().is_empty()
    {
      return Err(AuthError::InvalidToken);
    }
    Ok(claims)
  }
}

pub fn random_token() -> String {
  let mut bytes = [0_u8; 32];
  OsRng.fill_bytes(&mut bytes);
  URL_SAFE_NO_PAD.encode(bytes)
}

pub fn random_bytes<const N: usize>() -> [u8; N] {
  let mut bytes = [0_u8; N];
  OsRng.fill_bytes(&mut bytes);
  bytes
}

pub fn sha256_hex(value: &str) -> String {
  let digest = Sha256::digest(value.as_bytes());
  let mut output = String::with_capacity(64);
  for byte in digest {
    use std::fmt::Write as _;
    let _ = write!(&mut output, "{byte:02x}");
  }
  output
}

pub fn is_valid_pkce_value(value: &str) -> bool {
  (43..=128).contains(&value.len())
    && value.bytes().all(|byte| {
      byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
    })
}

pub fn verify_pkce_s256(verifier: &str, challenge: &str) -> bool {
  if !is_valid_pkce_value(verifier) || !is_valid_pkce_value(challenge) {
    return false;
  }
  let computed = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
  constant_time_eq(computed.as_bytes(), challenge.as_bytes())
}

pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
  left.len() == right.len() && bool::from(left.ct_eq(right))
}

#[cfg(test)]
mod tests {
  use chrono::{Duration, TimeZone};

  use super::*;
  use crate::auth::identifiers::new_id;

  fn signer() -> TokenSigner {
    TokenSigner::new(
      b"0123456789abcdef0123456789abcdef".to_vec(),
      "https://outpost.example.com".to_owned(),
      "https://outpost.example.com/mcp".to_owned(),
    )
  }

  fn claims(now: DateTime<Utc>) -> AccessTokenClaims {
    AccessTokenClaims {
      iss: "https://outpost.example.com".to_owned(),
      sub: new_id().to_string(),
      aud: "https://outpost.example.com/mcp".to_owned(),
      client_id: new_id().to_string(),
      scope: "outpost:read".to_owned(),
      iat: now.timestamp(),
      exp: (now + Duration::minutes(15)).timestamp(),
      jti: new_id().to_string(),
    }
  }

  #[test]
  fn signed_tokens_round_trip() {
    let now = Utc.with_ymd_and_hms(2026, 12, 15, 12, 0, 0).unwrap();
    let signer = signer();
    let claims = claims(now);
    let token = signer.sign(&claims).unwrap();
    assert_eq!(signer.verify(&token, now).unwrap(), claims);
  }

  #[test]
  fn tampered_tokens_are_rejected() {
    let now = Utc.with_ymd_and_hms(2026, 12, 15, 12, 0, 0).unwrap();
    let signer = signer();
    let token = signer.sign(&claims(now)).unwrap();
    let mut parts: Vec<String> = token.split('.').map(str::to_owned).collect();
    parts[1].replace_range(0..1, "A");
    let tampered = parts.join(".");
    assert_eq!(
      signer.verify(&tampered, now).unwrap_err(),
      AuthError::InvalidToken
    );
  }

  #[test]
  fn expired_and_wrong_audience_tokens_are_rejected() {
    let now = Utc.with_ymd_and_hms(2026, 12, 15, 12, 0, 0).unwrap();
    let signer = signer();
    let token = signer.sign(&claims(now)).unwrap();
    assert_eq!(
      signer
        .verify(&token, now + Duration::minutes(16))
        .unwrap_err(),
      AuthError::InvalidToken
    );

    let other = TokenSigner::new(
      b"0123456789abcdef0123456789abcdef".to_vec(),
      "https://outpost.example.com".to_owned(),
      "https://other.example.com/mcp".to_owned(),
    );
    assert_eq!(
      other.verify(&token, now).unwrap_err(),
      AuthError::InvalidToken
    );
  }

  #[test]
  fn pkce_s256_matches_rfc_example() {
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    let challenge = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
    assert!(verify_pkce_s256(verifier, challenge));
    assert!(!verify_pkce_s256(
      "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXl",
      challenge
    ));
  }

  #[test]
  fn opaque_tokens_are_random_and_hashable() {
    let first = random_token();
    let second = random_token();
    assert_ne!(first, second);
    let hash = sha256_hex(&first);
    assert_eq!(hash.len(), 64);
    assert_eq!(hash, sha256_hex(&first));
  }
}
