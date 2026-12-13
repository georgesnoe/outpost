# Outpost

Outpost lets an authorized AI client interact with a user's selected computer
through an Outpost-hosted MCP service.

## Repository layout

- apps/backend/: Rust backend executable.
- docs/: approved architecture, security, protocol, operation, and delivery documentation.
- Cargo.toml: root Cargo workspace.

## Rust workspace

The workspace currently contains the backend crate. The desktop agent will be
added as a separate Rust workspace member when its implementation phase begins.

Run the backend scaffold from the repository root:

    cargo run -p outpost-backend

See docs/README.md for the architecture and protocol references.
