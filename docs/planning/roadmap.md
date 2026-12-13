# Delivery roadmap

**Status:** Proposed — project initialization blocked until documentation approval.

## Phase 0 — Documentation and architecture

- [x] Confirm Rust backend and desktop agent.
- [x] Confirm Bun for TypeScript tooling and Cargo for Rust.
- [x] Confirm apps/backend/ directory name.
- [x] Confirm MCP and UDCP are separate protocols.
- [x] Confirm transport-independent UDCP from V1.
- [x] Confirm JSON as canonical UDCP V1 encoding.
- [x] Confirm Outpost Backend fulfills both OAuth Authorization Server and MCP Protected Resource Server roles.
- [x] Confirm heartbeat interval and offline threshold.
- [x] Approve UUIDv7 identifiers, timeout bounds, concurrency limits, and deduplication retention.
- [x] Approve capability negotiation and reconnect reconciliation rules.
- [x] Define operation-bound confirmation and audit requirements.
- [ ] Approve system architecture.
- [ ] Approve OAuth client registration, scopes, token, and consent details.
- [ ] Approve UDCP V1 specification and machine-readable schemas.
- [ ] Approve security model and detailed command safety boundaries.

## Phase 1 — Backend

Begins only after Phase 0 approval:

- Initialize Rust backend in apps/backend/.
- Implement MCP over Streamable HTTP using a maintained Rust MCP implementation.
- Implement Outpost OAuth authorization server and protected MCP resource behavior/discovery.
- Implement account/device registry foundations.
- Implement UDCP core validation and initial WebSocket adapter.
- Implement presence, selection, command routing, confirmation, and audit foundations.
- Add authorization and protocol conformance tests.

## Phase 2 — Desktop agent

- Implement device registration and secure credential storage.
- Implement outbound authenticated backend connection.
- Implement UDCP negotiation, heartbeat, capabilities, deduplication, and command lifecycle.
- Implement confirmation-evidence validation.
- Implement a restricted initial set of local tools.

## Phase 3 — Web frontend

Account, device, connection, selection, authorization, confirmation, and audit interfaces.

## Phase 4 — Additional transports and mobile

Local network, BLE, Bluetooth Classic where supported, then Expo React Native application. Reuse the same UDCP contract and conformance tests.

## Phase 5 — Hardening

Security review, load/reconnect/failure tests, protocol compatibility, deployment, observability, backup, and recovery.

## Rule

No Cargo, Bun, frontend, backend, or mobile project initialization and no dependency installation during Phase 0. Only documentation is changed.
