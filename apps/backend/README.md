# Outpost Backend

Rust backend service for Outpost.

## Current foundation

- Centralized environment configuration with startup validation.
- PostgreSQL connection pool managed by SeaORM and versioned migrations.
- Structured tracing with INFO/DEBUG on stdout and WARN/ERROR on stderr.
- Axum HTTP server with liveness/readiness endpoints and an Axum WebSocket
  endpoint for device authentication.
- Graceful shutdown on Ctrl+C and SIGTERM where supported.
- Account authentication (email + password) with opaque session tokens.
- OAuth 2.1 Authorization Server for MCP clients with PKCE S256.
- Protected-resource metadata and Bearer validation for the MCP resource.
- Device registration and Ed25519 challenge-response authentication.

The MCP protocol itself, UDCP routing, and business operations remain out of
scope for this step. `GET /mcp` authenticates requests and returns
`501 Not Implemented` until the MCP layer is attached.

## Configuration

Copy the root `.env.example` to `.env` and adjust the values. The root
`compose.yaml` uses the PostgreSQL settings from that same `.env` file.
The backend accepts `OUTPOST_DATABASE_URL`; `DATABASE_URL` is also accepted
as a fallback.

The database URL and `OUTPOST_TOKEN_SIGNING_KEY` are required. Keep database
credentials synchronized with `POSTGRES_USER`, `POSTGRES_PASSWORD`, and
`POSTGRES_DB`. If the password contains URL-reserved characters,
percent-encode it in the connection URL. Secrets are never included in
configuration debug output. Do not commit `.env` files.

Authentication-related variables (all optional unless noted):

| Variable                           | Default                        | Notes                                                            |
| ---------------------------------- | ------------------------------ | ---------------------------------------------------------------- |
| `OUTPOST_TOKEN_SIGNING_KEY`        | required                       | HS256 key, at least 32 random bytes.                             |
| `OUTPOST_PUBLIC_URL`               | `http://<host>:<port>`         | Public origin; drives issuer, resource URL, and cookie `Secure`. |
| `OUTPOST_OAUTH_SCOPES`             | `outpost:read outpost:operate` | Space-separated scope vocabulary.                                |
| `OUTPOST_OAUTH_DEFAULT_SCOPE`      | first configured scope         | Must be one of `OUTPOST_OAUTH_SCOPES`.                           |
| `OUTPOST_ACCESS_TOKEN_TTL_SECS`    | `900`                          | Bounded 60..3600.                                                |
| `OUTPOST_REFRESH_TOKEN_TTL_SECS`   | `2592000`                      | Bounded 300..31536000.                                           |
| `OUTPOST_AUTH_CODE_TTL_SECS`       | `300`                          | Bounded 30..600.                                                 |
| `OUTPOST_SESSION_TTL_SECS`         | `43200`                        | Bounded 300..2592000.                                            |
| `OUTPOST_DEVICE_AUTH_TIMEOUT_SECS` | `30`                           | Bounded 5..300.                                                  |

Configuration is loaded at runtime from the environment (optionally from
`.env`). Missing or invalid values fail startup before the HTTP listener is
bound.

## Local PostgreSQL

From the repository root:

- `docker compose up -d postgres`
- `docker compose ps`
- `cargo run -p outpost-backend`

The PostgreSQL 17 Alpine container stores its data in the named volume
`outpost-postgres-data`. `docker compose down` preserves that volume;
`docker compose down -v` deletes it.

Migrations run automatically on startup and create the account, session,
OAuth, and device tables.

### PostgreSQL integration tests

The authentication store includes integration tests for transaction boundaries
and concurrent one-time operations. They are ignored by the default test run
because they require a dedicated database.

Create an isolated test database once:

```powershell
docker compose exec -T postgres psql -U outpost -d postgres -c "CREATE DATABASE outpost_test;"
```

Set `OUTPOST_TEST_DATABASE_URL` to the connection URL for that database. Do not
point it at a database containing development or user data, and do not commit
the URL:

```powershell
$env:OUTPOST_TEST_DATABASE_URL = "postgres://<user>:<password>@127.0.0.1:5432/outpost_test"
cargo test --workspace postgres_tests -- --ignored --test-threads=1
```

The suite verifies password/session updates in one transaction, single-winner
refresh-token rotation, rollback when token insertion fails, single-use
authorization-code exchange under concurrency, and rollback of code
consumption if token insertion fails.

## Health endpoints

- `GET /api/health/live`: process liveness.
- `GET /api/health/ready`: checks PostgreSQL connectivity.

Both return HTTP 204 when healthy. Readiness returns HTTP 503 when PostgreSQL
cannot be reached.

All application API routes are served under `/api/`. The only exceptions are
MCP-related routes — `/mcp`, the OAuth 2.1 authorization-server endpoints
(`/oauth/*`), and OAuth/MCP discovery documents (`/.well-known/*`) — which stay
at the root paths required by the MCP and OAuth specifications.

## Account authentication

Passwords are hashed with Argon2id and must be at least 12 characters.
Session tokens are 32 random bytes encoded as base64url (no padding), stored
only as SHA-256 hashes. Clients may send the session token as
`Authorization: Bearer <token>` or via the `outpost_session` cookie
(`HttpOnly`, `SameSite=Lax`, `Secure` when the public URL is HTTPS).

| Method | Path                 | Description                                                    |
| ------ | -------------------- | -------------------------------------------------------------- |
| `POST` | `/api/auth/register` | Create an account.                                             |
| `POST` | `/api/auth/login`    | Verify credentials, return a session token and set the cookie. |
| `POST` | `/api/auth/logout`   | Revoke the current session and clear the cookie.               |
| `GET`  | `/api/auth/me`       | Return the authenticated account.                              |
| `POST` | `/api/auth/password` | Change the password; revokes all sessions.                     |

Error responses use a single JSON envelope:
`{"error":{"code","message","retryable","details"}}`.

## OAuth 2.1 Authorization Server

The backend acts as the authorization server for MCP clients and exposes the
MCP resource at `OUTPOST_PUBLIC_URL` + `/mcp`.

| Method | Path                                        | Description                                                         |
| ------ | ------------------------------------------- | ------------------------------------------------------------------- |
| `GET`  | `/.well-known/oauth-authorization-server`   | RFC 8414 metadata.                                                  |
| `GET`  | `/.well-known/oauth-protected-resource`     | RFC 9728 metadata.                                                  |
| `GET`  | `/.well-known/oauth-protected-resource/mcp` | Resource-specific metadata.                                         |
| `POST` | `/oauth/register`                           | Dynamic registration of public clients.                             |
| `GET`  | `/oauth/authorize`                          | Validate a request and return a consent summary (session required). |
| `POST` | `/oauth/authorize`                          | Approve or deny; returns the redirect URL (session required).       |
| `POST` | `/oauth/token`                              | Exchange an authorization code or rotate a refresh token.           |
| `POST` | `/oauth/revoke`                             | Revoke an access or refresh token.                                  |

Design decisions for this pass:

- Only public clients are registered (`token_endpoint_auth_method: none`).
  There is no client secret; security relies on PKCE and exact redirect URI
  matching.
- Redirect URIs must use `https`, or `http` for loopback hosts
  (`localhost`, `127.0.0.0/8`, `::1`). Fragments and embedded credentials are
  rejected.
- Only the authorization-code flow with PKCE `S256` is supported, plus
  `refresh_token` rotation. Refresh-token reuse revokes the whole token
  family and its access tokens.
- Access tokens are HS256 JWTs with `iss`, `sub`, `aud`, `client_id`,
  `scope`, `iat`, `exp`, and `jti`. The `jti` is recorded so tokens can be
  revoked before expiry.
- The scope vocabulary defaults to `outpost:read` and `outpost:operate`.
  Scope identifiers start with a lowercase ASCII letter and may contain
  lowercase letters, digits, `.`, `_`, `:`, and `-` (max 64 characters).
- `/mcp` returns `401` with a `WWW-Authenticate: Bearer
resource_metadata="..."` challenge when no valid token is presented.

Federated sign-in (Google, GitHub, Microsoft OIDC) is not implemented yet and
is future work.

## Device authentication

Devices authenticate over the WebSocket endpoint `GET /api/ws/device` using
Ed25519 challenge-response.

| Method   | Path                | Description                                            |
| -------- | ------------------- | ------------------------------------------------------ |
| `GET`    | `/api/devices`      | List devices for the authenticated account.            |
| `POST`   | `/api/devices`      | Register a device with a base64url Ed25519 public key. |
| `DELETE` | `/api/devices/{id}` | Revoke a device.                                       |
| `GET`    | `/api/ws/device`    | Challenge-response authentication WebSocket.           |

Protocol:

1. The server sends
   `{"type":"auth.challenge","challenge_id","challenge","expires_at"}`. The
   challenge is 32 random bytes, base64url encoded without padding.
2. The device signs the UTF-8 bytes of

   ```text
   outpost-device-auth-v1
   <challenge_id>
   <device_id>
   <challenge>
   ```

   and replies with
   `{"type":"auth.response","challenge_id","device_id","signature"}`, where
   `signature` is the base64url-encoded (no padding) 64-byte Ed25519
   signature.

3. The server verifies the key and signature and replies
   `{"type":"auth.ok","device_id","session_id"}`. Failures return
   `{"type":"auth.error","error":{...}}` followed by a WebSocket close using
   policy code `1008`.

Challenges expire after `OUTPOST_DEVICE_AUTH_TIMEOUT_SECS`. Frames are capped
at 1 MiB, and active sessions are closed on graceful shutdown. After
authentication the socket stays open pending the future UDCP adapter.

## Security notes

- Passwords, session tokens, authorization codes, refresh tokens, and signing
  keys are never logged or stored in plaintext.
- Authentication failures are logged to the audit target without secrets.
- Access-token validation checks the JWT signature, expiry, issuer,
  audience, `jti` record, revocation state, and scope/resource consistency.

## Development

From the repository root:

- `cargo check --workspace`
- `cargo test --workspace`
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo run -p outpost-backend`
