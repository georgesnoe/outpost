use std::sync::Arc;

use axum::{
  Router,
  extract::State,
  http::StatusCode,
  routing::{any, get},
};
use sea_orm::DatabaseConnection;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tower_http::trace::TraceLayer;
use tracing::{info, warn};

use crate::{
  auth::{
    clock::system_clock, device_routes, device_ws, oauth_routes,
    routes as auth_routes, service::AuthService, store::SeaOrmAuthStore,
  },
  config::{AuthConfig, ServerConfig},
  state::AppState,
};

pub async fn run(
  config: ServerConfig,
  auth_config: AuthConfig,
  database: DatabaseConnection,
) -> Result<(), std::io::Error> {
  let address = config.bind_address;
  let listener = TcpListener::bind(address).await?;
  let store = Arc::new(SeaOrmAuthStore::new(database.clone()));
  let auth = Arc::new(AuthService::new(store, auth_config, system_clock()));
  let (shutdown_sender, shutdown_receiver) = watch::channel(false);
  let state =
    AppState::new(auth, Some(database)).with_shutdown(shutdown_receiver);
  let application = router(state);

  info!(
    target: "outpost::technical",
    address = %listener.local_addr()?,
    "HTTP server is listening"
  );

  axum::serve(listener, application)
    .with_graceful_shutdown(async move {
      shutdown_signal().await;
      let _ = shutdown_sender.send(true);
    })
    .await
}

pub fn router(state: AppState) -> Router {
  Router::new()
    .route("/api/health/live", get(liveness))
    .route("/api/health/ready", get(readiness))
    .route("/api/ws/device", any(device_ws::device_ws))
    .merge(auth_routes::router())
    .merge(oauth_routes::router())
    .merge(device_routes::router())
    .layer(TraceLayer::new_for_http())
    .with_state(state)
}

async fn liveness() -> StatusCode {
  StatusCode::NO_CONTENT
}

async fn readiness(State(state): State<AppState>) -> StatusCode {
  let Some(database) = &state.database else {
    return StatusCode::SERVICE_UNAVAILABLE;
  };
  match database.ping().await {
    Ok(()) => StatusCode::NO_CONTENT,
    Err(error) => {
      warn!(
        target: "outpost::technical",
        error = %error,
        "readiness check failed"
      );
      StatusCode::SERVICE_UNAVAILABLE
    }
  }
}

async fn shutdown_signal() {
  let ctrl_c = async {
    tokio::signal::ctrl_c()
      .await
      .expect("failed to install Ctrl+C handler");
  };

  #[cfg(unix)]
  let terminate = async {
    tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
      .expect("failed to install SIGTERM handler")
      .recv()
      .await;
  };

  #[cfg(not(unix))]
  let terminate = std::future::pending::<()>();

  tokio::select! {
      _ = ctrl_c => {},
      _ = terminate => {},
  }

  info!(target: "outpost::technical", "shutdown signal received");
}

#[cfg(test)]
mod tests {
  use std::{sync::Arc, time::Duration as StdDuration};

  use axum::{
    body::Body,
    http::{Request, StatusCode},
    response::Response,
  };
  use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
  use chrono::{TimeZone, Utc};
  use ed25519_dalek::{Signer, SigningKey};
  use futures_util::{SinkExt, StreamExt};
  use http_body_util::BodyExt;
  use secrecy::SecretString;
  use serde_json::{Value, json};
  use sha2::{Digest, Sha256};
  use tokio_tungstenite::{connect_async, tungstenite::Message as WsMessage};
  use tower::ServiceExt;
  use url::Url;

  use super::*;
  use crate::{
    auth::{
      clock::{SharedClock, TestClock},
      memory_store::MemoryAuthStore,
      service::{AuthService, device_auth_message},
    },
    config::AuthConfig,
  };

  const PASSWORD: &str = "correct horse battery staple";
  const SIGNING_KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef";

  fn test_config() -> AuthConfig {
    AuthConfig {
      token_signing_key: SecretString::new(SIGNING_KEY.into()),
      public_url: "http://127.0.0.1:8080".to_owned(),
      resource_url: "http://127.0.0.1:8080/mcp".to_owned(),
      scopes: vec!["outpost:read".to_owned(), "outpost:operate".to_owned()],
      default_scope: "outpost:read".to_owned(),
      access_token_ttl: StdDuration::from_secs(900),
      refresh_token_ttl: StdDuration::from_secs(2_592_000),
      authorization_code_ttl: StdDuration::from_secs(300),
      session_ttl: StdDuration::from_secs(43_200),
      device_auth_timeout: StdDuration::from_secs(30),
    }
  }

  fn test_state() -> AppState {
    let now = Utc.with_ymd_and_hms(2026, 12, 15, 12, 0, 0).unwrap();
    let clock = Arc::new(TestClock::new(now));
    let shared: SharedClock = clock.clone();
    let store = Arc::new(MemoryAuthStore::new());
    let auth = Arc::new(AuthService::new(store, test_config(), shared));
    AppState::new(auth, None)
  }

  async fn json_response(response: Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
  }

  fn json_request(
    method: &str,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
  ) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = bearer {
      builder = builder.header("authorization", format!("Bearer {token}"));
    }
    match body {
      Some(body) => builder
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap(),
      None => builder.body(Body::empty()).unwrap(),
    }
  }

  #[tokio::test]
  async fn account_http_flow_uses_cookies_bearer_and_structured_errors() {
    let app = router(test_state());
    let register = app
      .clone()
      .oneshot(json_request(
        "POST",
        "/api/auth/register",
        None,
        Some(json!({"email": "Person@Example.com", "password": PASSWORD})),
      ))
      .await
      .unwrap();
    assert_eq!(register.status(), StatusCode::CREATED);
    let body = json_response(register).await;
    assert_eq!(body["email"], "person@example.com");

    let duplicate = app
      .clone()
      .oneshot(json_request(
        "POST",
        "/api/auth/register",
        None,
        Some(json!({"email": "person@example.com", "password": PASSWORD})),
      ))
      .await
      .unwrap();
    assert_eq!(duplicate.status(), StatusCode::CONFLICT);
    let body = json_response(duplicate).await;
    assert_eq!(body["error"]["code"], "conflict");

    let unauthenticated = app
      .clone()
      .oneshot(json_request("GET", "/api/auth/me", None, None))
      .await
      .unwrap();
    assert_eq!(unauthenticated.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
      unauthenticated.headers().get("www-authenticate").unwrap(),
      "Bearer"
    );
    let body = json_response(unauthenticated).await;
    assert_eq!(body["error"]["code"], "authentication_required");

    let login = app
      .clone()
      .oneshot(json_request(
        "POST",
        "/api/auth/login",
        None,
        Some(json!({"email": "person@example.com", "password": PASSWORD})),
      ))
      .await
      .unwrap();
    assert_eq!(login.status(), StatusCode::OK);
    let cookie = login
      .headers()
      .get("set-cookie")
      .unwrap()
      .to_str()
      .unwrap()
      .to_owned();
    assert!(cookie.contains("outpost_session="));
    assert!(cookie.contains("HttpOnly"));
    let body = json_response(login).await;
    let token = body["session_token"].as_str().unwrap().to_owned();

    let me = app
      .clone()
      .oneshot(json_request("GET", "/api/auth/me", Some(&token), None))
      .await
      .unwrap();
    assert_eq!(me.status(), StatusCode::OK);
    assert_eq!(json_response(me).await["email"], "person@example.com");

    let cookie_request = Request::builder()
      .method("GET")
      .uri("/api/auth/me")
      .header("cookie", format!("outpost_session={token}"))
      .body(Body::empty())
      .unwrap();
    let me_cookie = app.clone().oneshot(cookie_request).await.unwrap();
    assert_eq!(me_cookie.status(), StatusCode::OK);

    let logout = app
      .clone()
      .oneshot(json_request("POST", "/api/auth/logout", Some(&token), None))
      .await
      .unwrap();
    assert_eq!(logout.status(), StatusCode::NO_CONTENT);
    let me = app
      .clone()
      .oneshot(json_request("GET", "/api/auth/me", Some(&token), None))
      .await
      .unwrap();
    assert_eq!(me.status(), StatusCode::UNAUTHORIZED);
  }

  #[tokio::test]
  async fn oauth_http_discovery_registration_token_and_resource_protection() {
    let app = router(test_state());
    let metadata = app
      .clone()
      .oneshot(json_request(
        "GET",
        "/.well-known/oauth-authorization-server",
        None,
        None,
      ))
      .await
      .unwrap();
    assert_eq!(metadata.status(), StatusCode::OK);
    let metadata = json_response(metadata).await;
    assert_eq!(metadata["issuer"], "http://127.0.0.1:8080");
    assert_eq!(
      metadata["code_challenge_methods_supported"],
      json!(["S256"])
    );
    assert_eq!(
      metadata["token_endpoint"],
      "http://127.0.0.1:8080/oauth/token"
    );

    for uri in [
      "/.well-known/oauth-protected-resource",
      "/.well-known/oauth-protected-resource/mcp",
    ] {
      let resource = app
        .clone()
        .oneshot(json_request("GET", uri, None, None))
        .await
        .unwrap();
      assert_eq!(resource.status(), StatusCode::OK);
      let resource = json_response(resource).await;
      assert_eq!(resource["resource"], "http://127.0.0.1:8080/mcp");
      assert_eq!(
        resource["authorization_servers"],
        json!(["http://127.0.0.1:8080"])
      );
    }

    let register = app
      .clone()
      .oneshot(json_request(
        "POST",
        "/oauth/register",
        None,
        Some(json!({
          "client_name": "Test MCP Client",
          "redirect_uris": ["http://127.0.0.1:33418/callback"]
        })),
      ))
      .await
      .unwrap();
    assert_eq!(register.status(), StatusCode::CREATED);
    let client = json_response(register).await;
    let client_id = client["client_id"].as_str().unwrap().to_owned();

    let _ = app
      .clone()
      .oneshot(json_request(
        "POST",
        "/api/auth/register",
        None,
        Some(json!({"email": "person@example.com", "password": PASSWORD})),
      ))
      .await
      .unwrap();
    let login = app
      .clone()
      .oneshot(json_request(
        "POST",
        "/api/auth/login",
        None,
        Some(json!({"email": "person@example.com", "password": PASSWORD})),
      ))
      .await
      .unwrap();
    let session_token = json_response(login).await["session_token"]
      .as_str()
      .unwrap()
      .to_owned();

    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let query = url::form_urlencoded::Serializer::new(String::new())
      .append_pair("response_type", "code")
      .append_pair("client_id", &client_id)
      .append_pair("redirect_uri", "http://127.0.0.1:33418/callback")
      .append_pair("scope", "outpost:read")
      .append_pair("state", "state-1")
      .append_pair("resource", "http://127.0.0.1:8080/mcp")
      .append_pair("code_challenge", &challenge)
      .append_pair("code_challenge_method", "S256")
      .finish();
    let authorize_get = app
      .clone()
      .oneshot(json_request(
        "GET",
        &format!("/oauth/authorize?{query}"),
        Some(&session_token),
        None,
      ))
      .await
      .unwrap();
    assert_eq!(authorize_get.status(), StatusCode::OK);
    let consent = json_response(authorize_get).await;
    assert_eq!(consent["client_name"], "Test MCP Client");
    assert_eq!(consent["scope"], "outpost:read");

    let authorize_post = app
      .clone()
      .oneshot(json_request(
        "POST",
        "/oauth/authorize",
        Some(&session_token),
        Some(json!({
          "approve": true,
          "response_type": "code",
          "client_id": client_id,
          "redirect_uri": "http://127.0.0.1:33418/callback",
          "scope": "outpost:read",
          "state": "state-1",
          "resource": "http://127.0.0.1:8080/mcp",
          "code_challenge": challenge,
          "code_challenge_method": "S256"
        })),
      ))
      .await
      .unwrap();
    assert_eq!(authorize_post.status(), StatusCode::OK);
    let redirect = json_response(authorize_post).await["redirect_to"]
      .as_str()
      .unwrap()
      .to_owned();
    let code = Url::parse(&redirect)
      .unwrap()
      .query_pairs()
      .find(|(key, _)| key == "code")
      .unwrap()
      .1
      .into_owned();

    let form = url::form_urlencoded::Serializer::new(String::new())
      .append_pair("grant_type", "authorization_code")
      .append_pair("client_id", &client_id)
      .append_pair("code", &code)
      .append_pair("redirect_uri", "http://127.0.0.1:33418/callback")
      .append_pair("code_verifier", verifier)
      .finish();
    let token = app
      .clone()
      .oneshot(
        Request::builder()
          .method("POST")
          .uri("/oauth/token")
          .header("content-type", "application/x-www-form-urlencoded")
          .body(Body::from(form))
          .unwrap(),
      )
      .await
      .unwrap();
    assert_eq!(token.status(), StatusCode::OK);
    assert_eq!(token.headers().get("cache-control").unwrap(), "no-store");
    let tokens = json_response(token).await;
    let access_token = tokens["access_token"].as_str().unwrap().to_owned();
    let refresh_token = tokens["refresh_token"].as_str().unwrap().to_owned();

    let missing_token = app
      .clone()
      .oneshot(json_request("GET", "/mcp", None, None))
      .await
      .unwrap();
    assert_eq!(missing_token.status(), StatusCode::UNAUTHORIZED);
    let challenge_header = missing_token
      .headers()
      .get("www-authenticate")
      .unwrap()
      .to_str()
      .unwrap()
      .to_owned();
    assert!(challenge_header.contains(
      "resource_metadata=\"http://127.0.0.1:8080/.well-known/oauth-protected-resource/mcp\""
    ));
    assert_eq!(
      json_response(missing_token).await["error"]["code"],
      "invalid_token"
    );

    let mcp = app
      .clone()
      .oneshot(json_request("GET", "/mcp", Some(&access_token), None))
      .await
      .unwrap();
    assert_eq!(mcp.status(), StatusCode::NOT_IMPLEMENTED);

    let revoke_form = url::form_urlencoded::Serializer::new(String::new())
      .append_pair("token", &refresh_token)
      .append_pair("client_id", &client_id)
      .finish();
    let revoke = app
      .clone()
      .oneshot(
        Request::builder()
          .method("POST")
          .uri("/oauth/revoke")
          .header("content-type", "application/x-www-form-urlencoded")
          .body(Body::from(revoke_form))
          .unwrap(),
      )
      .await
      .unwrap();
    assert_eq!(revoke.status(), StatusCode::OK);
    let refresh_form = url::form_urlencoded::Serializer::new(String::new())
      .append_pair("grant_type", "refresh_token")
      .append_pair("client_id", &client_id)
      .append_pair("refresh_token", &refresh_token)
      .finish();
    let failed_refresh = app
      .clone()
      .oneshot(
        Request::builder()
          .method("POST")
          .uri("/oauth/token")
          .header("content-type", "application/x-www-form-urlencoded")
          .body(Body::from(refresh_form))
          .unwrap(),
      )
      .await
      .unwrap();
    assert_eq!(failed_refresh.status(), StatusCode::BAD_REQUEST);
    let failed_refresh = json_response(failed_refresh).await;
    assert_eq!(failed_refresh["error"], "invalid_grant");
  }

  #[tokio::test]
  async fn device_http_registration_list_and_revocation() {
    let state = test_state();
    let auth = state.auth.clone();
    auth.register("person@example.com", PASSWORD).await.unwrap();
    let session = auth
      .login("person@example.com", PASSWORD)
      .await
      .unwrap()
      .token;
    let signing_key = SigningKey::from_bytes(&[9_u8; 32]);
    let public_key =
      URL_SAFE_NO_PAD.encode(signing_key.verifying_key().to_bytes());
    let app = router(state);
    let register = app
      .clone()
      .oneshot(json_request(
        "POST",
        "/api/devices",
        Some(&session),
        Some(json!({"name": "Laptop", "public_key": public_key})),
      ))
      .await
      .unwrap();
    assert_eq!(register.status(), StatusCode::CREATED);
    let device = json_response(register).await;
    let device_id = device["id"].as_str().unwrap().to_owned();
    assert_eq!(device["status"], "active");

    let list = app
      .clone()
      .oneshot(json_request("GET", "/api/devices", Some(&session), None))
      .await
      .unwrap();
    assert_eq!(list.status(), StatusCode::OK);
    assert_eq!(json_response(list).await.as_array().unwrap().len(), 1);

    let revoke = app
      .clone()
      .oneshot(json_request(
        "DELETE",
        &format!("/api/devices/{device_id}"),
        Some(&session),
        None,
      ))
      .await
      .unwrap();
    assert_eq!(revoke.status(), StatusCode::NO_CONTENT);
    let second_revoke = app
      .clone()
      .oneshot(json_request(
        "DELETE",
        &format!("/api/devices/{device_id}"),
        Some(&session),
        None,
      ))
      .await
      .unwrap();
    assert_eq!(second_revoke.status(), StatusCode::NOT_FOUND);
  }

  #[tokio::test]
  async fn device_websocket_authenticates_with_ed25519_and_rejects_revoked_device()
   {
    let state = test_state();
    let auth = state.auth.clone();
    auth.register("person@example.com", PASSWORD).await.unwrap();
    let session = auth
      .login("person@example.com", PASSWORD)
      .await
      .unwrap()
      .token;
    let signing_key = SigningKey::from_bytes(&[3_u8; 32]);
    let public_key =
      URL_SAFE_NO_PAD.encode(signing_key.verifying_key().to_bytes());
    let device = auth
      .register_device(&session, "Workstation", &public_key)
      .await
      .unwrap();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = router(state.clone());
    let server = tokio::spawn(async move {
      let _ = axum::serve(listener, app).await;
    });

    let (mut socket, _) =
      connect_async(format!("ws://{address}/api/ws/device"))
        .await
        .unwrap();
    let challenge_message = socket.next().await.unwrap().unwrap();
    let WsMessage::Text(challenge_text) = challenge_message else {
      panic!("expected text challenge");
    };
    let challenge: Value = serde_json::from_str(&challenge_text).unwrap();
    assert_eq!(challenge["type"], "auth.challenge");
    let challenge_id = challenge["challenge_id"].as_str().unwrap();
    let challenge_value = challenge["challenge"].as_str().unwrap();
    let message = device_auth_message(
      challenge_id,
      &device.id.to_string(),
      challenge_value,
    );
    let signature =
      URL_SAFE_NO_PAD.encode(signing_key.sign(message.as_bytes()).to_bytes());
    let response = json!({
      "type": "auth.response",
      "challenge_id": challenge_id,
      "device_id": device.id.to_string(),
      "signature": signature
    });
    socket
      .send(WsMessage::Text(response.to_string().into()))
      .await
      .unwrap();
    let ok_message = socket.next().await.unwrap().unwrap();
    let WsMessage::Text(ok_text) = ok_message else {
      panic!("expected auth.ok text frame");
    };
    let ok: Value = serde_json::from_str(&ok_text).unwrap();
    assert_eq!(ok["type"], "auth.ok");
    assert_eq!(ok["device_id"], device.id.to_string());
    socket.close(None).await.unwrap();

    auth.revoke_device(&session, device.id).await.unwrap();
    let (mut revoked_socket, _) =
      connect_async(format!("ws://{address}/api/ws/device"))
        .await
        .unwrap();
    let challenge_message = revoked_socket.next().await.unwrap().unwrap();
    let WsMessage::Text(challenge_text) = challenge_message else {
      panic!("expected text challenge");
    };
    let challenge: Value = serde_json::from_str(&challenge_text).unwrap();
    let challenge_id = challenge["challenge_id"].as_str().unwrap();
    let challenge_value = challenge["challenge"].as_str().unwrap();
    let message = device_auth_message(
      challenge_id,
      &device.id.to_string(),
      challenge_value,
    );
    let signature =
      URL_SAFE_NO_PAD.encode(signing_key.sign(message.as_bytes()).to_bytes());
    let response = json!({
      "type": "auth.response",
      "challenge_id": challenge_id,
      "device_id": device.id.to_string(),
      "signature": signature
    });
    revoked_socket
      .send(WsMessage::Text(response.to_string().into()))
      .await
      .unwrap();
    let error_message = revoked_socket.next().await.unwrap().unwrap();
    let WsMessage::Text(error_text) = error_message else {
      panic!("expected auth.error text frame");
    };
    let error: Value = serde_json::from_str(&error_text).unwrap();
    assert_eq!(error["type"], "auth.error");
    assert_eq!(error["error"]["code"], "device_revoked");

    server.abort();
  }

  #[tokio::test]
  async fn health_endpoints_do_not_require_database_for_liveness() {
    let app = router(test_state());
    let live = app
      .clone()
      .oneshot(json_request("GET", "/api/health/live", None, None))
      .await
      .unwrap();
    assert_eq!(live.status(), StatusCode::NO_CONTENT);
    let ready = app
      .clone()
      .oneshot(json_request("GET", "/api/health/ready", None, None))
      .await
      .unwrap();
    assert_eq!(ready.status(), StatusCode::SERVICE_UNAVAILABLE);
  }
}
