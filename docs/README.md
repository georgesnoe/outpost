# Outpost - documentation

Outpost lets an authorized AI client interact with a user's selected computer through an Outpost-hosted MCP service.

## Protocol and authorization boundaries

- MCP is the AI-facing protocol. Compatible AI clients discover and invoke tools through MCP over Streamable HTTP.
- Outpost Backend fulfills both the OAuth Authorization Server and MCP Protected Resource Server roles. The two are logical responsibilities and do not require separate deployable services.
- OAuth authorization protects the MCP resource. The implementation follows the current MCP authorization profile and relevant OAuth security requirements.
- UDCP is Outpost's internal, transport-independent device communication protocol. It carries presence, capabilities, commands, acknowledgements, results, errors, cancellations, confirmations, and events.
- JSON is the canonical UDCP V1 message encoding for every transport. WebSocket is the initial implementation.
- The desktop agent runs on the user's computer and initiates an outbound authenticated connection to Outpost Backend.
- UDCP does not replace MCP. MCP does not define the internal device command protocol.

## V1 operational parameters

- Heartbeat every 30 seconds; mark a device offline after 4 consecutive missed heartbeats.
- Default command timeout: 60 seconds; global maximum: 300 seconds. MCP clients may optionally request a timeout within account policy.
- Per-device admission limit: 5 active commands and 20 queued commands.
- Command deduplication retention: 24 hours after terminal state.
- Security-audit retention: configured by OUTPOST_AUDIT_RETENTION_MS (milliseconds); initial deployment target: 7 days (604800000 ms).
- UDCP schemas: JSON Schema Draft 2020-12, grouped by message family; confirmation hashes use RFC 8785 JCS + SHA-256.
- Desktop agents use per-device asymmetric credentials; private keys remain on-device.
- Outpost-generated identifiers use UUIDv7.
- Capability versions must match exactly; protocol negotiation selects the highest common minor version within a common major.
- Reconnect performs state reconciliation, not general event replay or automatic command resumption.
- Operations requiring interactive approval under effective policy use explicit, operation-bound, single-use confirmation (5-minute default expiry); persistent scoped grants are revocable and audited. Forced process termination always requires explicit authorization.
- A timed-out command may have an unknown real-world outcome. V1 does not blindly retry it and does not promise exactly-once execution.

## Technology decisions

| Area                     | Technology                                           |
| ------------------------ | ---------------------------------------------------- |
| Backend                  | Rust                                                 |
| Desktop agent            | Rust                                                 |
| Web frontend             | TypeScript                                           |
| Mobile, later            | Expo React Native + TypeScript                       |
| JS tooling               | Bun                                                  |
| Rust workspace           | Cargo                                                |
| Shared protocol contract | Versioned specification and machine-readable schemas |

The repository may have a root package.json for Bun scripts, without a pnpm workspace file. Rust workspace management uses Cargo. The backend crate lives in apps/backend/ (not apps/cloud/). It uses Tokio, Axum, SeaORM, and PostgreSQL 17. A local PostgreSQL service is defined in the root compose.yaml. Runtime settings are supplied through environment variables; see the root .env.example.

## Documentation map

- architecture/: system boundaries and flows.
- decisions/: architecture decision records.
- udcp/: protocol overview and normative V1 specification.
- operations/: functional contracts, authorization rules, and technical constraints for desktop V1 operations.
- udcp/schemas/v1/: Draft 2020-12 message-family and per-operation schemas plus conformance fixtures.
- security/: OAuth, device identity, authorization, and threats.
- planning/: delivery phases and non-goals.

## Scope rule

The documentation has been reviewed and approved. Backend initialization is underway in apps/backend/. Dependencies and additional application projects will be introduced deliberately as their implementation phases begin.
