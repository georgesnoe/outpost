use axum::{
  extract::{
    State,
    ws::{
      CloseFrame, Message, WebSocket, WebSocketUpgrade,
      close_code::{AWAY, POLICY},
    },
  },
  response::Response,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::Duration;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
  auth::{identifiers::new_id, tokens::random_bytes},
  error::AuthError,
  state::AppState,
};

const MAX_MESSAGE_SIZE: usize = 1024 * 1024;

#[derive(Serialize)]
struct AuthChallenge {
  #[serde(rename = "type")]
  kind: &'static str,
  challenge_id: String,
  challenge: String,
  expires_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthResponse {
  #[serde(rename = "type")]
  kind: String,
  challenge_id: String,
  device_id: String,
  signature: String,
}

#[derive(Serialize)]
struct AuthOk {
  #[serde(rename = "type")]
  kind: &'static str,
  device_id: Uuid,
  session_id: Uuid,
}

pub async fn device_ws(
  State(state): State<AppState>,
  ws: WebSocketUpgrade,
) -> Response {
  ws.max_message_size(MAX_MESSAGE_SIZE)
    .max_frame_size(MAX_MESSAGE_SIZE)
    .on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: AppState) {
  let challenge_id = new_id().to_string();
  let challenge = URL_SAFE_NO_PAD.encode(random_bytes::<32>());
  let config = state.auth.config();
  let expires_at = state.auth.now()
    + Duration::from_std(config.device_auth_timeout)
      .unwrap_or_else(|_| Duration::seconds(30));
  let challenge_frame = AuthChallenge {
    kind: "auth.challenge",
    challenge_id: challenge_id.clone(),
    challenge: challenge.clone(),
    expires_at,
  };
  let Ok(challenge_json) = serde_json::to_string(&challenge_frame) else {
    return;
  };
  if socket
    .send(Message::Text(challenge_json.into()))
    .await
    .is_err()
  {
    return;
  }

  let response_text = loop {
    let remaining = expires_at - state.auth.now();
    let remaining = remaining.to_std().unwrap_or(std::time::Duration::ZERO);
    if remaining.is_zero() {
      send_auth_error(
        &mut socket,
        &AuthError::DeviceAuthenticationFailed,
        Some("authentication challenge expired"),
      )
      .await;
      return;
    }
    match tokio::time::timeout(remaining, socket.next()).await {
      Ok(Some(Ok(Message::Text(text)))) => break text,
      Ok(Some(Ok(Message::Binary(_)))) => {
        send_auth_error(
          &mut socket,
          &AuthError::MalformedMessage,
          Some("binary frames are not accepted for device authentication"),
        )
        .await;
        return;
      }
      Ok(Some(Ok(Message::Ping(payload)))) => {
        if socket.send(Message::Pong(payload)).await.is_err() {
          return;
        }
      }
      Ok(Some(Ok(Message::Pong(_)))) => {}
      Ok(Some(Ok(Message::Close(_)))) | Ok(None) | Ok(Some(Err(_))) => {
        return;
      }
      Err(_) => {
        send_auth_error(
          &mut socket,
          &AuthError::DeviceAuthenticationFailed,
          Some("authentication challenge expired"),
        )
        .await;
        return;
      }
    }
  };

  let parsed: Result<AuthResponse, _> = serde_json::from_str(&response_text);
  let response: AuthResponse = match parsed {
    Ok(response)
      if response.kind == "auth.response"
        && response.challenge_id == challenge_id =>
    {
      response
    }
    Ok(_) => {
      send_auth_error(
        &mut socket,
        &AuthError::MalformedMessage,
        Some("invalid authentication response"),
      )
      .await;
      return;
    }
    Err(_) => {
      send_auth_error(
        &mut socket,
        &AuthError::MalformedMessage,
        Some("malformed authentication response"),
      )
      .await;
      return;
    }
  };

  let device = match state
    .auth
    .authenticate_device(
      &response.device_id,
      &challenge_id,
      &challenge,
      &response.signature,
    )
    .await
  {
    Ok(device) => device,
    Err(error) => {
      send_auth_error(&mut socket, &error, None).await;
      return;
    }
  };

  let ok_frame = AuthOk {
    kind: "auth.ok",
    device_id: device.id,
    session_id: new_id(),
  };
  let Ok(ok_json) = serde_json::to_string(&ok_frame) else {
    return;
  };
  if socket.send(Message::Text(ok_json.into())).await.is_err() {
    return;
  }
  tracing::debug!(
    target: "outpost::technical",
    device_id = %device.id,
    session_id = %ok_frame.session_id,
    "device authentication completed"
  );

  let mut shutdown = state.shutdown.clone();
  loop {
    tokio::select! {
      changed = shutdown.changed() => {
        if changed.is_err() || *shutdown.borrow() {
          let _ = socket
            .send(Message::Close(Some(CloseFrame {
              code: AWAY,
              reason: "server_shutdown".into(),
            })))
            .await;
          break;
        }
      }
      message = socket.next() => {
        match message {
          None | Some(Err(_)) | Some(Ok(Message::Close(_))) => break,
          Some(Ok(Message::Ping(payload))) => {
            if socket.send(Message::Pong(payload)).await.is_err() {
              break;
            }
          }
          Some(Ok(Message::Pong(_))) => {}
          Some(Ok(Message::Binary(_))) => {
            send_auth_error(
              &mut socket,
              &AuthError::MalformedMessage,
              Some("binary frames are not supported"),
            )
            .await;
            break;
          }
          Some(Ok(Message::Text(_))) => {
            tracing::debug!(
              target: "outpost::technical",
              device_id = %device.id,
              "received post-authentication frame before UDCP adapter is attached"
            );
          }
        }
      }
    }
  }
}

async fn send_auth_error(
  socket: &mut WebSocket,
  error: &AuthError,
  message_override: Option<&str>,
) {
  let message = message_override
    .map(str::to_owned)
    .unwrap_or_else(|| error.public_message());
  let frame = serde_json::json!({
    "type": "auth.error",
    "error": {
      "code": error.code(),
      "message": message,
      "retryable": false,
      "details": {}
    }
  });
  if let Ok(text) = serde_json::to_string(&frame) {
    let _ = socket.send(Message::Text(text.into())).await;
  }
  let _ = socket
    .send(Message::Close(Some(CloseFrame {
      code: POLICY,
      reason: "authentication_failed".into(),
    })))
    .await;
}
