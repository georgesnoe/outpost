# Outpost — documentation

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
- Default command timeout: 10 seconds, configurable per account from 1 to 300 seconds.
- Per-device admission limit: 5 active commands and 20 queued commands.
- Command deduplication retention: at least 24 hours after terminal state.
- Outpost-generated identifiers use UUIDv7.
- Capability versions must match exactly; protocol negotiation selects the highest common minor version within a common major.
- Reconnect performs state reconciliation, not general event replay or automatic command resumption.
- Sensitive operations require explicit, operation-bound, single-use confirmation, with a 5-minute default expiry and audit evidence.
- A timed-out command may have an unknown real-world outcome. V1 does not blindly retry it and does not promise exactly-once execution.

## Technology decisions

| Area | Technology |
|---|---|
| Backend | Rust |
| Desktop agent | Rust |
| Web frontend | TypeScript |
| Mobile, later | Expo React Native + TypeScript |
| JS tooling | Bun |
| Rust workspace | Cargo |
| Shared protocol contract | Versioned specification and machine-readable schemas |

The repository may have a root package.json for Bun scripts, without a pnpm workspace file. Rust workspace management uses Cargo. The future backend directory is apps/backend/, not apps/cloud/.

## Documentation map

- architecture/: system boundaries and flows.
- decisions/: architecture decision records.
- udcp/: protocol overview and normative V1 specification.
- security/: OAuth, device identity, authorization, and threats.
- planning/: delivery phases and non-goals.

## Scope rule

This phase changes documentation only. Do not initialize Cargo, Bun, frontend, backend, or mobile projects; do not install dependencies. Backend implementation begins only after the documentation is reviewed and approved.
