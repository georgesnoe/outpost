use axum::{
  Json, Router,
  extract::State,
  http::{HeaderMap, HeaderValue, StatusCode, header::SET_COOKIE},
  routing::{get, post},
};
use chrono::{DateTime, Utc};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
  auth::{
    extract::{SessionAuth, session_cookie_header, session_token_from_headers},
    model::Account,
  },
  error::ApiError,
  state::AppState,
};

#[derive(Deserialize)]
struct RegisterRequest {
  email: String,
  password: String,
}

#[derive(Deserialize)]
struct LoginRequest {
  email: String,
  password: String,
}

#[derive(Deserialize)]
struct ChangePasswordRequest {
  current_password: String,
  new_password: String,
}

#[derive(Serialize)]
pub struct AccountResponse {
  id: Uuid,
  email: String,
  created_at: DateTime<Utc>,
  updated_at: DateTime<Utc>,
}

impl From<&Account> for AccountResponse {
  fn from(account: &Account) -> Self {
    Self {
      id: account.id,
      email: account.email.clone(),
      created_at: account.created_at,
      updated_at: account.updated_at,
    }
  }
}

#[derive(Serialize)]
struct LoginResponse {
  account: AccountResponse,
  session_token: String,
  token_type: &'static str,
  expires_at: DateTime<Utc>,
}

pub fn router() -> Router<AppState> {
  Router::new()
    .route("/api/auth/register", post(register))
    .route("/api/auth/login", post(login))
    .route("/api/auth/logout", post(logout))
    .route("/api/auth/me", get(me))
    .route("/api/auth/password", post(change_password))
}

async fn register(
  State(state): State<AppState>,
  Json(request): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<AccountResponse>), ApiError> {
  let account = state
    .auth
    .register(&request.email, &request.password)
    .await?;
  Ok((StatusCode::CREATED, Json(AccountResponse::from(&account))))
}

async fn login(
  State(state): State<AppState>,
  Json(request): Json<LoginRequest>,
) -> Result<impl axum::response::IntoResponse, ApiError> {
  let result = state.auth.login(&request.email, &request.password).await?;
  let max_age = state.auth.config().session_ttl.as_secs() as i64;
  let secure = state.auth.config().public_url.starts_with("https://");
  let cookie = session_cookie_header(&result.token, max_age, secure);
  let mut headers = HeaderMap::new();
  if let Ok(value) = HeaderValue::from_str(&cookie) {
    headers.insert(SET_COOKIE, value);
  }
  let body = LoginResponse {
    account: AccountResponse::from(&result.account),
    session_token: result.token,
    token_type: "Bearer",
    expires_at: result.expires_at,
  };
  Ok((headers, Json(body)))
}

async fn logout(
  State(state): State<AppState>,
  headers: HeaderMap,
) -> Result<impl axum::response::IntoResponse, ApiError> {
  if let Some(token) = session_token_from_headers(&headers) {
    state.auth.logout(&token).await?;
  }
  let secure = state.auth.config().public_url.starts_with("https://");
  let clearance = session_cookie_header("", 0, secure);
  let mut response_headers = HeaderMap::new();
  if let Ok(value) = HeaderValue::from_str(&clearance) {
    response_headers.insert(SET_COOKIE, value);
  }
  Ok((response_headers, StatusCode::NO_CONTENT))
}

async fn me(auth: SessionAuth) -> Json<AccountResponse> {
  Json(AccountResponse::from(&auth.account))
}

async fn change_password(
  State(state): State<AppState>,
  auth: SessionAuth,
  Json(request): Json<ChangePasswordRequest>,
) -> Result<StatusCode, ApiError> {
  state
    .auth
    .change_password(
      &auth.token,
      &request.current_password,
      &request.new_password,
    )
    .await?;
  Ok(StatusCode::NO_CONTENT)
}
