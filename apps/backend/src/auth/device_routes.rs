use axum::{
  Json, Router,
  extract::{Path, State, rejection::JsonRejection},
  http::StatusCode,
  routing::{delete, get},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
  auth::{extract::SessionAuth, model::Device},
  error::{ApiError, AuthError},
  state::AppState,
};

pub fn router() -> Router<AppState> {
  Router::new()
    .route("/api/devices", get(list_devices).post(register_device))
    .route("/api/devices/{id}", delete(revoke_device))
}

#[derive(Deserialize)]
struct RegisterDeviceRequest {
  name: String,
  public_key: String,
}

#[derive(Serialize)]
struct DeviceResponse {
  id: Uuid,
  name: String,
  public_key: String,
  status: &'static str,
  created_at: DateTime<Utc>,
  updated_at: DateTime<Utc>,
  revoked_at: Option<DateTime<Utc>>,
}

impl From<&Device> for DeviceResponse {
  fn from(device: &Device) -> Self {
    Self {
      id: device.id,
      name: device.name.clone(),
      public_key: device.public_key.clone(),
      status: device.status.as_str(),
      created_at: device.created_at,
      updated_at: device.updated_at,
      revoked_at: device.revoked_at,
    }
  }
}

async fn register_device(
  State(state): State<AppState>,
  session: SessionAuth,
  payload: Result<Json<RegisterDeviceRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<DeviceResponse>), ApiError> {
  let Json(request) = payload.map_err(|error| {
    ApiError::new(AuthError::validation("body", error.body_text()))
  })?;
  let device = state
    .auth
    .register_device(&session.token, &request.name, &request.public_key)
    .await?;
  Ok((StatusCode::CREATED, Json(DeviceResponse::from(&device))))
}

async fn list_devices(
  State(state): State<AppState>,
  session: SessionAuth,
) -> Result<Json<Vec<DeviceResponse>>, ApiError> {
  let devices = state.auth.list_devices(&session.token).await?;
  Ok(Json(devices.iter().map(DeviceResponse::from).collect()))
}

async fn revoke_device(
  State(state): State<AppState>,
  session: SessionAuth,
  Path(device_id): Path<String>,
) -> Result<StatusCode, ApiError> {
  let device_id = Uuid::parse_str(&device_id).map_err(|_| {
    ApiError::new(AuthError::validation("device_id", "device id is invalid"))
  })?;
  state.auth.revoke_device(&session.token, device_id).await?;
  Ok(StatusCode::NO_CONTENT)
}
