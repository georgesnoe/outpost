use axum::{
  extract::FromRequestParts,
  http::{HeaderMap, header::AUTHORIZATION, request::Parts},
};

use crate::{
  auth::{model::Account, service::ResourcePrincipal},
  error::{ApiError, AuthError},
  state::AppState,
};

const SESSION_COOKIE: &str = "outpost_session";

pub fn bearer_token(headers: &HeaderMap) -> Option<String> {
  let value = headers.get(AUTHORIZATION)?.to_str().ok()?.trim();
  let (scheme, token) = value.split_once(' ')?;
  if !scheme.eq_ignore_ascii_case("bearer") {
    return None;
  }
  let token = token.trim();
  if token.is_empty() {
    None
  } else {
    Some(token.to_owned())
  }
}

pub fn session_token_from_headers(headers: &HeaderMap) -> Option<String> {
  if let Some(token) = bearer_token(headers) {
    return Some(token);
  }
  let cookie_header = headers.get(axum::http::header::COOKIE)?.to_str().ok()?;
  for cookie in cookie_header.split(';') {
    let cookie = cookie.trim();
    if let Some((name, value)) = cookie.split_once('=')
      && name.trim() == SESSION_COOKIE
    {
      let value = value.trim();
      if !value.is_empty() {
        return Some(value.to_owned());
      }
    }
  }
  None
}

pub fn session_cookie_header(
  token: &str,
  max_age_secs: i64,
  secure: bool,
) -> String {
  let mut value = format!(
    "{SESSION_COOKIE}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age_secs}"
  );
  if secure {
    value.push_str("; Secure");
  }
  value
}

pub struct SessionAuth {
  pub account: Account,
  pub token: String,
}

impl FromRequestParts<AppState> for SessionAuth {
  type Rejection = ApiError;

  async fn from_request_parts(
    parts: &mut Parts,
    state: &AppState,
  ) -> Result<Self, Self::Rejection> {
    let token = session_token_from_headers(&parts.headers)
      .ok_or_else(|| ApiError::new(AuthError::Unauthenticated))?;
    let account = state
      .auth
      .authenticate_session(&token)
      .await
      .map_err(ApiError::new)?;
    Ok(Self { account, token })
  }
}

pub struct OAuthAccessToken {
  pub principal: ResourcePrincipal,
}

impl FromRequestParts<AppState> for OAuthAccessToken {
  type Rejection = ApiError;

  async fn from_request_parts(
    parts: &mut Parts,
    state: &AppState,
  ) -> Result<Self, Self::Rejection> {
    let resource_metadata_url = format!(
      "{}/.well-known/oauth-protected-resource/mcp",
      state.auth.config().public_url
    );
    let token = bearer_token(&parts.headers).ok_or_else(|| {
      ApiError::with_bearer_challenge(
        AuthError::InvalidToken,
        &resource_metadata_url,
      )
    })?;
    let principal =
      state
        .auth
        .validate_access_token(&token)
        .await
        .map_err(|error| {
          ApiError::with_bearer_challenge(error, &resource_metadata_url)
        })?;
    Ok(Self { principal })
  }
}
