# ADR-0002 — Transport-independent UDCP

**Status:** Accepted  
**Date:** 2026-12-13

## Context

Outpost is expected to support Internet, local network, Bluetooth Low Energy, and Bluetooth Classic where supported. Binding the protocol to WebSocket would make later transports costly and risk semantic drift.

## Decision

UDCP V1 defines one canonical application-message contract independently of transport. JSON is the canonical V1 encoding on every transport. The protocol specifies the envelope, message types, payload schemas, identity references, correlation, command lifecycle, errors, acknowledgements, deadlines, cancellation, capabilities, confirmation evidence, and compatibility.

The first implemented adapter will use WebSocket over an outbound desktop-agent connection. Local network and Bluetooth are future adapters, not first-release implementations. A future binary encoding may be considered through explicit negotiation, without changing existing message semantics.

A transport adapter may define framing and transport metadata, but MUST preserve canonical UDCP message semantics. Transport connection IDs MUST NOT be used as durable device identities.

## V1 operational parameters

- Agent heartbeat interval: 30 seconds.
- Device becomes offline after 4 consecutive missed heartbeats (approximately 120 seconds).
- System default command timeout: 60,000 ms.
- Global command timeout maximum: 300,000 ms; accounts may set a lower maximum and configure their own default.
- MCP clients may optionally request a timeout per command, subject to account policy; the backend computes the authoritative deadline.
- Per-device admission limit: 5 active commands and 20 queued commands.
- Command state and deduplication records are retained for 24 hours after terminal state.
- Security-audit retention is configured through OUTPOST_AUDIT_RETENTION_MS (milliseconds); the initial deployment target is 604,800,000 ms (7 days).
- UDCP schemas use JSON Schema Draft 2020-12, organized by message family with shared definitions.
- Confirmation parameter hashes use RFC 8785 JCS canonicalization followed by SHA-256.
- Each device authenticates with its own asymmetric key pair; private keys stay on-device and public keys are stored by the backend.
- Outpost-generated identifiers use UUIDv7.
- Capability versions are matched exactly; protocol negotiation selects the highest common minor version within a common major.
- Reconnect performs state reconciliation; V1 has no general durable event replay and does not automatically resume in-flight commands.
- Operations requiring interactive approval under effective policy use explicit, operation-bound, single-use confirmation (5-minute default expiry); persistent scoped grants are revocable and audited. Forced process termination always requires explicit authorization.
- A timeout or lost response does not prove non-execution. V1 does not blindly retry commands with an unknown outcome and does not promise exactly-once execution.

The normative message contract is documented in ../udcp/specification-v1.md.

## Consequences

- Protocol conformance tests are first-class deliverables.
- Delivery guarantees are defined at the protocol layer.
- Transport-specific metadata stays outside canonical payloads.
- Version negotiation and schema evolution are required from V1.
- All transports share the same JSON message definitions and semantics.
- Operation-specific schemas and shared Rust/TypeScript bindings must be generated from a versioned contract before implementation.
