# Outpost

Outpost lets an authorized AI client interact with a user's selected computer
through an Outpost-hosted MCP service.

## Repository layout

- `apps/backend/`: Rust backend executable.
- `docs/`: approved architecture, security, protocol, operation, and delivery documentation.
- `Cargo.toml`: root Cargo workspace.
- `compose.yaml`: local PostgreSQL 17 service.

## Prerequisites

- Rust stable.
- Docker Engine with the Docker Compose plugin.

## Start PostgreSQL

1. Copy `.env.example` to `.env`.
2. Review the PostgreSQL credentials and change `POSTGRES_PASSWORD`.
3. Start the database:

       docker compose up -d postgres

4. Wait until it is healthy:

       docker compose ps

PostgreSQL data is stored in the named volume `outpost-postgres-data` and
survives container recreation. The database port is published on loopback only.
The sample credentials are for local development, not production.

## Start the backend

Once PostgreSQL is healthy:

    cargo run -p outpost-backend

The backend listens on `OUTPOST_HOST:OUTPOST_PORT` (defaults to
`127.0.0.1:8080`). It applies pending SeaORM migrations before accepting
requests.

Health endpoints:

- `GET /health/live`
- `GET /health/ready` (also checks PostgreSQL)

Stop PostgreSQL without deleting its data:

    docker compose down

To delete the database and its persisted data deliberately:

    docker compose down -v

See `apps/backend/README.md` for configuration details and development
commands, and `docs/README.md` for architecture and protocol references.
