# Outpost Backend

Rust backend service for Outpost.

## Current foundation

- Centralized environment configuration with startup validation.
- PostgreSQL connection pool managed by SeaORM.
- SeaORM migration runner (no domain migrations have been added yet).
- Structured tracing with INFO/DEBUG on stdout and WARN/ERROR on stderr.
- Axum HTTP server with liveness and readiness endpoints.
- Graceful shutdown on Ctrl+C and SIGTERM where supported.

MCP, OAuth, account/device services, UDCP routing, and business operations remain out of scope for this foundation step.

## Configuration

Copy the root `.env.example` to `.env` and adjust the values. The root
`compose.yaml` uses the PostgreSQL settings from that same `.env` file.
The backend accepts `OUTPOST_DATABASE_URL`; `DATABASE_URL` is also accepted
as a fallback.

The database URL is required. Keep its credentials synchronized with
`POSTGRES_USER`, `POSTGRES_PASSWORD`, and `POSTGRES_DB`. If the password
contains URL-reserved characters, percent-encode it in the connection URL.
Secrets are never included in configuration debug output. Do not commit
`.env` files.

## Local PostgreSQL

From the repository root:

- `docker compose up -d postgres`
- `docker compose ps`
- `cargo run -p outpost-backend`

The PostgreSQL 17 Alpine container stores its data in the named volume
`outpost-postgres-data`. `docker compose down` preserves that volume;
`docker compose down -v` deletes it.

## Health endpoints

- `GET /health/live`: process liveness.
- `GET /health/ready`: checks PostgreSQL connectivity.

Both return HTTP 204 when healthy. Readiness returns HTTP 503 when PostgreSQL
cannot be reached.

## Development

From the repository root:

- `cargo check --workspace`
- `cargo test --workspace`
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo run -p outpost-backend`
