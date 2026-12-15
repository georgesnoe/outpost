use axum::{
  Json, Router,
  extract::{
    Form, Query, State,
    rejection::{FormRejection, JsonRejection},
  },
  http::{StatusCode, header},
  response::{IntoResponse, Response},
  routing::{any, get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
  auth::{
    extract::{OAuthAccessToken, SessionAuth},
    service::{AuthorizationRequest, TokenResponse},
  },
  error::{ApiError, AuthError},
  state::AppState,
};

pub fn router() -> Router<AppState> {
  Router::new()
    .route(
      "/.well-known/oauth-authorization-server",
      get(authorization_server_metadata),
    )
    .route(
      "/.well-known/oauth-protected-resource",
      get(protected_resource_metadata),
    )
    .route(
      "/.well-known/oauth-protected-resource/mcp",
      get(protected_resource_metadata),
    )
    .route("/oauth/register", post(register_client))
    .route("/oauth/authorize", get(authorize_get).post(authorize_post))
    .route("/oauth/token", post(token))
    .route("/oauth/revoke", post(revoke))
    .route("/mcp", any(mcp_probe))
}

#[derive(Serialize)]
struct AuthorizationServerMetadata {
  issuer: String,
  authorization_endpoint: String,
  token_endpoint: String,
  registration_endpoint: String,
  revocation_endpoint: String,
  response_types_supported: Vec<&'static str>,
  grant_types_supported: Vec<&'static str>,
  code_challenge_methods_supported: Vec<&'static str>,
  token_endpoint_auth_methods_supported: Vec<&'static str>,
  revocation_endpoint_auth_methods_supported: Vec<&'static str>,
  scopes_supported: Vec<String>,
}

async fn authorization_server_metadata(
  State(state): State<AppState>,
) -> Json<AuthorizationServerMetadata> {
  let config = state.auth.config();
  let base = &config.public_url;
  Json(AuthorizationServerMetadata {
    issuer: base.clone(),
    authorization_endpoint: format!("{base}/oauth/authorize"),
    token_endpoint: format!("{base}/oauth/token"),
    registration_endpoint: format!("{base}/oauth/register"),
    revocation_endpoint: format!("{base}/oauth/revoke"),
    response_types_supported: vec!["code"],
    grant_types_supported: vec!["authorization_code", "refresh_token"],
    code_challenge_methods_supported: vec!["S256"],
    token_endpoint_auth_methods_supported: vec!["none"],
    revocation_endpoint_auth_methods_supported: vec!["none"],
    scopes_supported: config.scopes.clone(),
  })
}

#[derive(Serialize)]
struct ProtectedResourceMetadata {
  resource: String,
  authorization_servers: Vec<String>,
  bearer_methods_supported: Vec<&'static str>,
  scopes_supported: Vec<String>,
  resource_name: &'static str,
}

async fn protected_resource_metadata(
  State(state): State<AppState>,
) -> Json<ProtectedResourceMetadata> {
  let config = state.auth.config();
  Json(ProtectedResourceMetadata {
    resource: config.resource_url.clone(),
    authorization_servers: vec![config.public_url.clone()],
    bearer_methods_supported: vec!["header"],
    scopes_supported: config.scopes.clone(),
    resource_name: "Outpost MCP",
  })
}

#[derive(Deserialize)]
struct ClientRegistrationRequest {
  #[serde(default)]
  client_name: Option<String>,
  redirect_uris: Vec<String>,
  #[serde(default)]
  token_endpoint_auth_method: Option<String>,
  #[serde(default)]
  grant_types: Option<Vec<String>>,
  #[serde(default)]
  response_types: Option<Vec<String>>,
}

#[derive(Serialize)]
struct ClientRegistrationResponse {
  client_id: Uuid,
  client_name: String,
  redirect_uris: Vec<String>,
  grant_types: Vec<&'static str>,
  response_types: Vec<&'static str>,
  token_endpoint_auth_method: &'static str,
  client_id_issued_at: i64,
}

async fn register_client(
  State(state): State<AppState>,
  payload: Result<Json<ClientRegistrationRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<ClientRegistrationResponse>), ApiError> {
  let Json(request) = payload.map_err(|error| {
    ApiError::new(AuthError::validation("body", error.body_text()))
  })?;
  if let Some(method) = request
    .token_endpoint_auth_method
    .as_deref()
    .map(str::trim)
    .filter(|value| !value.is_empty())
    && method != "none"
  {
    return Err(
      AuthError::InvalidRequest {
        message: "only public clients using token_endpoint_auth_method none are supported"
          .to_owned(),
      }
      .into(),
    );
  }
  if let Some(grant_types) = &request.grant_types
    && (grant_types.is_empty()
      || grant_types.iter().any(|value| {
        !matches!(value.as_str(), "authorization_code" | "refresh_token")
      })
      || !grant_types
        .iter()
        .any(|value| value == "authorization_code"))
  {
    return Err(
      AuthError::InvalidRequest {
        message: "unsupported grant_types for this registration".to_owned(),
      }
      .into(),
    );
  }
  if let Some(response_types) = &request.response_types
    && (response_types.is_empty()
      || response_types.iter().any(|value| value != "code"))
  {
    return Err(
      AuthError::InvalidRequest {
        message: "only response_type code is supported".to_owned(),
      }
      .into(),
    );
  }
  let name = request
    .client_name
    .unwrap_or_else(|| "MCP client".to_owned());
  let client = state
    .auth
    .register_oauth_client(&name, &request.redirect_uris)
    .await?;
  let response = ClientRegistrationResponse {
    client_id: client.id,
    client_name: client.name,
    redirect_uris: client.redirect_uris,
    grant_types: vec!["authorization_code", "refresh_token"],
    response_types: vec!["code"],
    token_endpoint_auth_method: "none",
    client_id_issued_at: client.created_at.timestamp(),
  };
  Ok((StatusCode::CREATED, Json(response)))
}

#[derive(Deserialize)]
struct AuthorizeQuery {
  response_type: Option<String>,
  client_id: Option<String>,
  redirect_uri: Option<String>,
  scope: Option<String>,
  state: Option<String>,
  resource: Option<String>,
  code_challenge: Option<String>,
  code_challenge_method: Option<String>,
}

impl AuthorizeQuery {
  fn into_request(self) -> Result<AuthorizationRequest, AuthError> {
    Ok(AuthorizationRequest {
      response_type: required(self.response_type, "response_type")?,
      client_id: required(self.client_id, "client_id")?,
      redirect_uri: required(self.redirect_uri, "redirect_uri")?,
      scope: self.scope,
      state: required(self.state, "state")?,
      resource: self.resource,
      code_challenge: required(self.code_challenge, "code_challenge")?,
      code_challenge_method: required(
        self.code_challenge_method,
        "code_challenge_method",
      )?,
    })
  }
}

#[derive(Serialize)]
struct AuthorizationConsentResponse {
  client_id: Uuid,
  client_name: String,
  redirect_uri: String,
  scope: String,
  resource: String,
  state: String,
}

async fn authorize_get(
  State(state): State<AppState>,
  session: SessionAuth,
  Query(query): Query<AuthorizeQuery>,
) -> Result<Json<AuthorizationConsentResponse>, ApiError> {
  let request = query.into_request()?;
  let validated = state
    .auth
    .validate_authorization_request(&session.token, &request)
    .await?;
  Ok(Json(AuthorizationConsentResponse {
    client_id: validated.client.id,
    client_name: validated.client.name,
    redirect_uri: validated.redirect_uri,
    scope: validated.scope,
    resource: validated.resource,
    state: validated.state,
  }))
}

#[derive(Deserialize)]
struct AuthorizeDecisionRequest {
  #[serde(flatten)]
  request: AuthorizationRequest,
  approve: bool,
}

#[derive(Serialize)]
struct AuthorizationDecisionResponse {
  redirect_to: String,
}

async fn authorize_post(
  State(state): State<AppState>,
  session: SessionAuth,
  payload: Result<Json<AuthorizeDecisionRequest>, JsonRejection>,
) -> Result<Json<AuthorizationDecisionResponse>, ApiError> {
  let Json(request) = payload.map_err(|error| {
    ApiError::new(AuthError::validation("body", error.body_text()))
  })?;
  let result = state
    .auth
    .decide_authorization(&session.token, &request.request, request.approve)
    .await?;
  Ok(Json(AuthorizationDecisionResponse {
    redirect_to: result.redirect_to,
  }))
}

#[derive(Deserialize)]
struct TokenForm {
  grant_type: Option<String>,
  code: Option<String>,
  redirect_uri: Option<String>,
  code_verifier: Option<String>,
  client_id: Option<String>,
  refresh_token: Option<String>,
  scope: Option<String>,
}

async fn token(
  State(state): State<AppState>,
  payload: Result<Form<TokenForm>, FormRejection>,
) -> Response {
  let form = match payload {
    Ok(Form(form)) => form,
    Err(_) => {
      return oauth_error_response(ApiError::new(AuthError::InvalidRequest {
        message: "request body must be application/x-www-form-urlencoded"
          .to_owned(),
      }));
    }
  };
  let grant_type = form.grant_type.unwrap_or_default();
  let result = match grant_type.trim() {
    "authorization_code" => {
      let parsed =
        (|| -> Result<(String, String, String, String), AuthError> {
          let client_id = required(form.client_id, "client_id")?;
          let code = required(form.code, "code")?;
          let redirect_uri = required(form.redirect_uri, "redirect_uri")?;
          let code_verifier = required(form.code_verifier, "code_verifier")?;
          Ok((client_id, code, redirect_uri, code_verifier))
        })();
      match parsed {
        Ok((client_id, code, redirect_uri, code_verifier)) => {
          state
            .auth
            .exchange_authorization_code(
              &client_id,
              &code,
              &redirect_uri,
              &code_verifier,
            )
            .await
        }
        Err(error) => Err(error),
      }
    }
    "refresh_token" => {
      let parsed = (|| -> Result<(String, String), AuthError> {
        let client_id = required(form.client_id, "client_id")?;
        let refresh_token = required(form.refresh_token, "refresh_token")?;
        Ok((client_id, refresh_token))
      })();
      match parsed {
        Ok((client_id, refresh_token)) => {
          state
            .auth
            .exchange_refresh_token(
              &client_id,
              &refresh_token,
              form.scope.as_deref(),
            )
            .await
        }
        Err(error) => Err(error),
      }
    }
    "" => Err(AuthError::InvalidRequest {
      message: "grant_type is required".to_owned(),
    }),
    _ => Err(AuthError::UnsupportedGrantType),
  };
  match result {
    Ok(response) => token_success_response(response),
    Err(error) => oauth_error_response(ApiError::new(error)),
  }
}

#[derive(Deserialize)]
struct RevokeForm {
  token: Option<String>,
  token_type_hint: Option<String>,
  client_id: Option<String>,
}

async fn revoke(
  State(state): State<AppState>,
  payload: Result<Form<RevokeForm>, FormRejection>,
) -> Response {
  let form = match payload {
    Ok(Form(form)) => form,
    Err(_) => {
      return oauth_error_response(ApiError::new(AuthError::InvalidRequest {
        message: "request body must be application/x-www-form-urlencoded"
          .to_owned(),
      }));
    }
  };
  let Some(token) = form.token.filter(|value| !value.trim().is_empty()) else {
    return oauth_error_response(ApiError::new(AuthError::InvalidRequest {
      message: "token is required".to_owned(),
    }));
  };
  match state
    .auth
    .revoke_token(
      form.client_id.as_deref(),
      &token,
      form.token_type_hint.as_deref(),
    )
    .await
  {
    Ok(()) => {
      (StatusCode::OK, [(header::CACHE_CONTROL, "no-store")]).into_response()
    }
    Err(error) => oauth_error_response(ApiError::new(error)),
  }
}

async fn mcp_probe(
  access_token: OAuthAccessToken,
) -> Result<StatusCode, ApiError> {
  tracing::debug!(
    target: "outpost::technical",
    account_id = %access_token.principal.account_id,
    client_id = %access_token.principal.client_id,
    scope = %access_token.principal.scope,
    resource = %access_token.principal.resource,
    jti = %access_token.principal.jti,
    expires_at = %access_token.principal.expires_at,
    "authenticated MCP request"
  );
  Err(ApiError::new(AuthError::NotImplemented))
}

fn required(value: Option<String>, name: &str) -> Result<String, AuthError> {
  value
    .filter(|value| !value.trim().is_empty())
    .ok_or_else(|| AuthError::InvalidRequest {
      message: format!("{name} is required"),
    })
}

fn token_success_response(response: TokenResponse) -> Response {
  let mut reply = Json(response).into_response();
  reply.headers_mut().insert(
    header::CACHE_CONTROL,
    header::HeaderValue::from_static("no-store"),
  );
  reply
    .headers_mut()
    .insert(header::PRAGMA, header::HeaderValue::from_static("no-cache"));
  reply
}

fn oauth_error_response(error: ApiError) -> Response {
  let error = error.error;
  let status = match error.oauth_error_code() {
    "invalid_client" => StatusCode::UNAUTHORIZED,
    "server_error" => StatusCode::INTERNAL_SERVER_ERROR,
    _ => StatusCode::BAD_REQUEST,
  };
  let body = serde_json::json!({
    "error": error.oauth_error_code(),
    "error_description": error.public_message(),
  });
  let mut response = (status, Json(body)).into_response();
  response.headers_mut().insert(
    header::CACHE_CONTROL,
    header::HeaderValue::from_static("no-store"),
  );
  response
    .headers_mut()
    .insert(header::PRAGMA, header::HeaderValue::from_static("no-cache"));
  response
}

// Keep chrono in the API surface for serialized timestamps in future endpoints.
#[allow(dead_code)]
fn _timestamp_type(_: DateTime<Utc>) {}
