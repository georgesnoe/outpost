# Delivery roadmap

**Status:** Documentation approved; Phase 1 initialization in progress.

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

Documentation has been approved. Phase 1 initialization is underway:

- [x] Initialize Rust backend workspace and binary crate in apps/backend/.
- Implement MCP over Streamable HTTP using a maintained Rust MCP implementation.
- Implement Outpost OAuth authorization server and protected MCP resource behavior/discovery.
- Implement account/device registry foundations.
- Implement UDCP core validation and initial WebSocket adapter.
- Implement presence, selection, command routing, confirmation, and audit foundations.
- Add authorization and protocol conformance tests.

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
