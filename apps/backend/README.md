# Outpost Backend

Rust backend workspace member for the Outpost service.

This crate is the initial executable scaffold only. MCP, OAuth, account/device
services, UDCP routing, persistence, and network listeners will be implemented
in subsequent steps according to the approved documentation.

## Development

From the repository root:

- cargo check
- cargo test
- cargo fmt --all -- --check
- cargo clippy --workspace --all-targets -- -D warnings
- cargo run -p outpost-backend
