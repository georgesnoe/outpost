# UDCP — goals and scope

**Status:** V1 operational decisions accepted; wire specification draft for review  
**Target protocol version:** 1.0  
**Canonical encoding:** JSON  
**Initial transport:** WebSocket

## Purpose and boundary

UDCP (Outpost Device Communication Protocol) is the transport-independent application protocol between Outpost Backend and registered device agents. It is not an AI tool protocol and does not replace MCP.

MCP remains the AI-facing protocol. Outpost Backend validates the MCP request, applies account and device policy, translates the authorized operation into a UDCP command, and maps the device outcome back to an MCP result.

The normative V1 contract is defined in [UDCP V1 specification](specification-v1.md).

## V1 goals

- One canonical JSON message model shared by all transports.
- Device identity, presence, health, and capability reporting.
- Explicit device selection and safe command routing.
- Request/response and asynchronous device events.
- Correlation, acknowledgement, timeout, cancellation, and error semantics.
- Rust and TypeScript interoperability through shared, versioned schemas.
- Compatibility rules that prevent silent semantic changes.
- Authenticated and encrypted transport connections.

## V1 non-goals

- Defining MCP tools or prompt semantics.
- Remote desktop video.
- Bulk file transfer.
- Implementing Bluetooth or direct LAN adapters.
- Operating-system-specific command implementation.
- Automatic resumption of commands after a device disconnects.
- General durable replay of all events after reconnect.

## Message families

| Family          | Direction        | Purpose                                        |
| --------------- | ---------------- | ---------------------------------------------- |
| hello / welcome | Agent → backend  | Session establishment and protocol negotiation |
| heartbeat       | Agent → backend  | Liveness signal                                |
| capabilities    | Agent → backend  | Capability declaration and updates             |
| command         | Backend → agent  | Request a device operation                     |
| ack             | Agent → backend  | Command receipt and acceptance/rejection       |
| result          | Agent → backend  | Terminal command outcome                       |
| error           | Either direction | Protocol/session-level error                   |
| cancel          | Backend → agent  | Request cancellation                           |
| event           | Agent → backend  | Device-originated asynchronous event           |
| goodbye         | Either direction | Graceful session termination                   |
| command_state   | Agent → backend  | Non-terminal command execution-state update    |

Exact payloads, state transitions, limits, and examples are specified in specification-v1.md.

## Canonical encoding and envelope

JSON is the canonical V1 application-message encoding for every transport. WebSocket, LAN, and future Bluetooth adapters carry the same logical JSON messages. Transport framing and metadata must not alter application semantics.

Every message has a protocol identifier, protocol version, message type, message ID, send timestamp, source, and payload. Correlation and target fields are included when required by the message type.

Transport socket IDs and connection handles are never canonical UDCP identifiers.

## Identifiers

Outpost-generated identifiers use UUIDv7. This applies to message, command, device, event, and confirmation identifiers. UUIDs are identifiers, not secrets, credentials, or authorization proofs.

A command ID remains unchanged when the same logical command is redelivered. A new logical command always receives a new command ID. Message IDs identify individual protocol messages and therefore differ when a message is newly created.

## Presence and heartbeat

- The agent sends a heartbeat every 30 seconds while connected.
- The backend marks a device offline after 4 consecutive missed heartbeats (approximately 120 seconds).
- Reconnection requires device authentication and a new UDCP handshake.
- The handshake refreshes current presence and capability state.
- V1 does not automatically resume commands that were in flight when a connection was lost.

## Command lifecycle, timeout, and deduplication

The command lifecycle distinguishes creation, dispatch, receipt, acceptance/rejection, execution, and terminal outcome.

- Default command timeout: 60 seconds.
- The global maximum command timeout is 300 seconds; the account may configure a lower maximum and its own default within the allowed bounds.
- An MCP client may optionally request a timeout per command. The backend validates it against account policy and computes the authoritative deadline.
- Per-device limit: 5 active commands and 20 queued commands. Exceeding either limit produces an explicit overload error; commands are not silently dropped.
- The backend retains command state and deduplication records for 24 hours after the command reaches a terminal state. Security-audit retention is separate and is configured by OUTPOST_AUDIT_RETENTION_MS in milliseconds; the initial deployment target is seven days (604800000 ms).
- Duplicate delivery with the same command ID must not cause a second execution. The agent returns the known command state/result where available.
- An acknowledgement confirms receipt/acceptance only; it does not prove completion.
- Timeout does not prove that the operation did not occur. If execution may have started, the outcome can be unknown.
- V1 never blindly retries a command with an unknown outcome and does not promise exactly-once execution.
- Automatic command resumption after reconnect is out of scope.

The five-active-command limit is a protocol admission limit, not a guarantee that every operation may safely run in parallel. The agent may serialize conflicting operations according to operation-specific execution policy.

## Capabilities

The initial desktop operation set covers system.info; filesystem.list/read/search/create/move/rename/delete; screen.list, window.list, screen.capture; process.list/open/close; and network.interfaces/connections/port_check/connectivity/discovery. Each operation has its own capability identifier and version. The agent advertises only the operations supported by its platform. Functional contracts and permission rules are defined in ../operations/desktop-operations-v1.md.

Filesystem deletion is always sensitive and requires explicit user confirmation. Other operations with side effects are subject to the operation authorization matrix. Filesystem access is constrained to user-authorized locations and must prevent path traversal.

The agent reports the capabilities it implements and the integer versions it supports. The backend intersects agent support with server support and account policy.

- A capability is usable only when the agent and backend support the same capability version.
- V1 requests one exact capability version per command.
- Missing, disabled, or incompatible capabilities are rejected explicitly.
- Technical support does not imply authorization. Account, user, device, and operation policy are checked independently.
- A capability version is incremented when its command or result semantics change incompatibly. Backward-compatible optional fields do not require a new capability version.

## Events and reconnection

V1 does not provide general durable event replay. After reconnect, the agent sends a fresh hello and current capability declaration; the backend rebuilds presence from the new authenticated session.

The agent also reports known non-terminal commands and recent terminal command IDs/results still retained in its 24-hour deduplication window. This is reconciliation metadata, not permission to resume or re-execute commands. The backend marks unresolved commands from the previous session as outcome unknown unless authoritative terminal evidence is received.

The backend may maintain its own durable audit history, independently of UDCP event delivery. Audit history is not a transport replay queue.

## Sensitive operations and confirmation

Sensitive operations always require explicit user confirmation, even after general computer access has been authorized.

A confirmation is:

- bound to one command, one target device, one operation, and the exact canonical parameters;
- represented by a UUIDv7 confirmation ID and a hash of the canonical operation parameters;
- approved or denied by an authenticated Outpost user;
- single-use and time-limited (5 minutes by default);
- invalidated if the command, target device, operation, or parameters change.

The backend records requested, approved, denied, expired, cancelled, and consumed outcomes in an append-only audit history. Retention is configured independently through OUTPOST_AUDIT_RETENTION_MS (milliseconds). The command is not dispatched until valid approval exists. The agent accepts a sensitive command only when its authorization evidence matches the command and parameter hash over the authenticated backend connection.

## Transport independence

A transport adapter establishes and authenticates a connection, frames canonical messages, transmits them, reports connection loss/restoration, and enforces transport-specific limits. It must not reinterpret message payloads or change command semantics.

The initial WebSocket adapter uses one UTF-8 JSON message per WebSocket text frame. Binary frames are not used for UDCP V1 application messages. Other transports must preserve the same logical messages and state transitions.

## Security

Device identity is distinct from user identity, MCP client identity, and transport connection identity. Devices are registered and revocable, use unique rotatable credentials, and authenticate their transport.

The backend authorizes every command against the authenticated user, account membership, selected device, capability, and operation policy. Secrets must not appear in routine logs. High-impact operations require explicit confirmation.

## Versioning and compatibility

- V1 protocol version is 1.0.
- A session is accepted only when the agent and backend share the same major version.
- Within a major version, the negotiated minor version is the highest minor version supported by both sides.
- A message may use only fields and message types defined at or below the negotiated minor version.
- Unknown optional fields are ignored; required fields remain strictly validated.
- Unknown message types are rejected with an explicit unsupported-message error unless they are defined as negotiated extensions.
- Capability versions are negotiated independently from the protocol minor version.
- Breaking changes require a new major protocol version. Backward-compatible additions use a minor version.
- Deprecated fields are documented and never repurposed.

## Decisions captured for V1

| Question                | V1 decision                                                    |
| ----------------------- | -------------------------------------------------------------- |
| Identifier format       | UUIDv7 for Outpost-generated IDs                               |
| Default command timeout | 60 seconds                                                     |
| Timeout bounds          | 1,000–300,000 ms; 300,000 ms global maximum                    |
| Per-command timeout     | Optional MCP-client request, subject to account policy         |
| Deduplication retention | 24 hours after terminal state                                  |
| Audit retention         | Environment variable in ms; 7 days for initial deployment      |
| Per-device concurrency  | 5 active; 20 queued                                            |
| Capability negotiation  | Highest common protocol minor; exact common capability version |
| Reconnect               | State reconciliation, no general event replay                  |
| Sensitive confirmation  | Single-use, operation-bound, 5-minute default expiry, audited  |

## Related documents

- [UDCP V1 specification](specification-v1.md) — normative message contract.
- [System architecture](../architecture/system-architecture.md).
- [Security model](../security/security-model.md).
- [ADR-0002](../decisions/ADR-0002-transport-independent-udcp.md).
