# Delivery roadmap

**Status:** Documentation approved; backend foundation initialized. Phase 1 implementation is in progress.

## Phase 0 - Documentation and architecture

- [x] Confirm Rust backend and desktop agent.
- [x] Confirm Bun for TypeScript tooling and Cargo for Rust.
- [x] Confirm apps/backend/ directory name.
- [x] Confirm MCP and UDCP are separate protocols.
- [x] Confirm transport-independent UDCP from V1.
- [x] Confirm JSON as canonical UDCP V1 encoding.
- [x] Confirm Outpost Backend fulfills both OAuth Authorization Server and MCP Protected Resource Server roles.
- [x] Confirm heartbeat interval and offline threshold.
- [x] Approve UUIDv7 identifiers, timeout bounds (60-second default, 300-second global maximum), concurrency limits, and 24-hour deduplication retention.
- [x] Approve optional MCP-client timeout requests subject to account policy.
- [x] Approve configurable audit retention through OUTPOST_AUDIT_RETENTION_MS; initial deployment target is seven days.
- [x] Approve JSON Schema Draft 2020-12 organization and RFC 8785 JCS parameter hashing.
- [x] Approve per-device asymmetric credentials with local private-key storage and backend public-key verification.
- [x] Confirm Outpost account sign-in through email/password, Google, GitHub, and Microsoft.
- [x] Approve capability negotiation and reconnect reconciliation rules.
- [x] Define operation-bound confirmation and audit requirements.
- [x] Approve system architecture.
- [x] Approve OAuth client registration, scopes, token, and consent details.
- [x] Define V1 desktop operation families and functional contracts, including local permission and confirmation policies.
- [x] Complete initial operation-specific UDCP Draft 2020-12 schemas and positive/negative conformance fixtures.
- [x] Approve security model and detailed command safety boundaries.

## Phase 1 - Backend

Documentation has been approved. The initial backend foundation is in place:

- [x] Initialize Rust backend workspace and binary crate in apps/backend/.
- [x] Establish modular application entry point and centralized environment configuration.
- [x] Add PostgreSQL connection pool and SeaORM migration runner.
- [x] Add PostgreSQL 17 Alpine Docker Compose service with persistent named volume and health check; verify the container becomes healthy.
- [x] Add structured stdout/stderr logging and centralized application errors.
- [x] Add Axum HTTP listener, liveness/readiness endpoints, and graceful shutdown.
- [x] Add initial configuration unit tests and verify formatting, compilation, tests, and Clippy.
- [ ] Implement MCP over Streamable HTTP using a maintained Rust MCP implementation.
- [ ] Implement Outpost OAuth authorization server and protected MCP resource behavior/discovery.
- [ ] Implement account/device registry foundations.
- [ ] Implement UDCP core validation and initial WebSocket adapter.
- [ ] Implement presence, selection, command routing, confirmation, and audit foundations.
- [ ] Add authorization and protocol conformance tests.

The migration runner is initialized but contains no domain migrations yet. Audit
retention is loaded from configuration; enforcing retention will be part of the
persistent audit-storage implementation. Until then, logs are emitted to the
process output streams and their retention is controlled by the runtime/deployment
environment.

## Phase 2 - Desktop agent

- Implement device registration and secure credential storage.
- Implement outbound authenticated backend connection.
- Implement UDCP negotiation, heartbeat, capabilities, deduplication, and command lifecycle.
- Implement confirmation-evidence validation.
- Implement a restricted initial set of local tools.

## Phase 3 - Web frontend

Account, device, connection, selection, authorization, confirmation, and audit interfaces.

## Phase 4 - Additional transports and mobile

Local network, BLE, Bluetooth Classic where supported, then Expo React Native application. Reuse the same UDCP contract and conformance tests.

## Phase 5 - Hardening

Security review, load/reconnect/failure tests, protocol compatibility, deployment, observability, backup, and recovery.

## Rule

Phase 0 was documentation-only. Project initialization is now permitted following explicit documentation approval. Dependencies will be introduced deliberately as implementation work requires them.
