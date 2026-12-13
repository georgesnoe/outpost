# UDCP V1 — normative protocol specification

**Status:** Draft for architectural review  
**Protocol version:** 1.0  
**Encoding:** UTF-8 JSON  
**Initial transport binding:** WebSocket  
**Normative language:** MUST, MUST NOT, SHOULD, SHOULD NOT, and MAY are used in their usual standards sense.

## 1. Scope

UDCP defines the application-level contract between Outpost Backend and a registered Outpost device agent. It defines logical messages, identifiers, negotiation, command lifecycle, errors, capability checks, confirmation evidence, and reconnect behavior.

UDCP does not define MCP tools, user-facing UI, operating-system APIs, bulk file transfer, or the physical transport. MCP requests are authorized and translated by Outpost Backend before becoming UDCP commands.

All transports MUST preserve the message semantics in this document. WebSocket is the first transport binding, not part of the protocol's identity.

## 2. Protocol invariants

1. A device is identified by its registered device ID, never by a socket or connection ID.
2. A command is identified by a stable command ID across duplicate deliveries.
3. A message ID identifies one individual protocol message.
4. Acknowledgement is not completion.
5. A timeout is not proof of non-execution.
6. The backend is authoritative for account policy, device selection, deadlines, and user confirmation.
7. The agent MUST NOT execute a command that fails authentication, schema validation, capability validation, deadline validation, or authorization checks.
8. Duplicate delivery MUST NOT cause a second execution of the same command ID.
9. UDCP does not promise exactly-once execution.
10. Operations requiring interactive approval under the effective policy require operation-bound, single-use confirmation. Persistent permission grants are represented by backend policy decisions and cannot be supplied or altered by an MCP client.
11. Transport changes MUST NOT change message meaning or command state transitions.

## 3. Identifiers and common data types

### 3.1 Identifier format

Outpost-generated IDs MUST be UUIDv7 strings in canonical lowercase hyphenated representation.

UUIDv7 is used for device_id, message_id, command_id, event_id, confirmation_id, and session_id.

IDs are not credentials and MUST NOT be treated as authorization secrets. Externally assigned identifiers may be carried only in explicitly designated metadata fields and MUST NOT replace UDCP IDs.

### 3.2 Timestamps and durations

- Timestamps use RFC 3339 UTC strings with a Z suffix.
- Durations are integer milliseconds.
- The backend computes the authoritative command deadline using its own clock.
- The agent MUST treat a command as expired when its received deadline has passed according to its clock, but the backend remains authoritative for terminal command state.
- Implementations SHOULD maintain clock synchronization. Clock skew MUST NOT extend a backend deadline.

### 3.3 JSON rules

- JSON object member names are case-sensitive.
- UTF-8 is required.
- NaN and Infinity are invalid JSON values.
- Unknown optional fields are ignored.
- Missing required fields, invalid types, and invalid enum values cause validation failure.
- Implementations MUST preserve integer precision for IDs and timestamps; identifiers are strings.
- V1 application messages MUST NOT exceed 1 MiB after UTF-8 encoding. Large file contents are out of scope and must use a future dedicated transfer mechanism.

### 3.4 Machine-readable schemas and canonical JSON

UDCP V1 payloads MUST be validated against JSON Schema Draft 2020-12. The schema source is transport-independent and shared by the Rust backend, Rust desktop agent, and TypeScript clients.

Schemas are organized by message family under docs/udcp/schemas/v1/:

- common/ contains reusable identifiers, timestamps, envelope, and shared definitions.
- session/ contains handshake, welcome, heartbeat, and goodbye messages.
- device/ contains device presence and capability declarations.
- command/ contains command, acknowledgement, state, result, cancellation, and error messages.
- events/ contains asynchronous event messages.
- index.schema.json is the versioned entry point.

Each message family has its own schema and references shared definitions. Every schema declares a stable, versioned $id. The schema set is the source of truth; generated Rust and TypeScript types MUST NOT drift from it. The versioned entry point is docs/udcp/schemas/v1/index.schema.json; operation parameter/result contracts are under operations/ and indexed by operations/index.schema.json. Shared valid and invalid fixtures are under fixtures/ and are mandatory conformance inputs.

For deterministic hashing of confirmation parameters, implementations MUST use JSON Canonicalization Scheme (JCS), RFC 8785, before computing SHA-256. The hash covers the canonical JSON representation of the exact parameters object, not the enclosing command or transport frame. Implementations MUST use compatible RFC 8785 implementations and shared test vectors.

## 4. Canonical message envelope

Every UDCP message uses the following envelope:

    {
      "protocol": "udcp",
      "version": {
        "major": 1,
        "minor": 0
      },
      "type": "message_type",
      "message_id": "019b0000-0000-7000-8000-000000000001",
      "sent_at": "2026-12-13T12:00:00Z",
      "source": {
        "kind": "agent",
        "device_id": "019b0000-0000-7000-8000-000000000002"
      },
      "target": {
        "kind": "backend"
      },
      "correlation_id": "019b0000-0000-7000-8000-000000000003",
      "payload": {}
    }

### 4.1 Required fields

| Field          | Type            | Rule                                                               |
| -------------- | --------------- | ------------------------------------------------------------------ |
| protocol       | string          | MUST equal udcp                                                    |
| version.major  | integer         | Required; V1 is 1                                                  |
| version.minor  | integer         | Required; negotiated minor version                                 |
| type           | string          | Registered message type                                            |
| message_id     | UUIDv7 string   | Unique per message                                                 |
| sent_at        | RFC 3339 string | UTC                                                                |
| source         | object          | Logical sender                                                     |
| target         | object          | Logical recipient when applicable                                  |
| correlation_id | UUIDv7 string   | Required for messages belonging to a command or handshake exchange |
| payload        | object          | Type-specific body                                                 |

The correlation_id field is omitted when no related exchange exists. Target may be omitted only for messages whose direction and session make the recipient unambiguous.

### 4.2 Source and target

Source kinds are backend and agent. An agent source MUST include device_id. A backend source MUST NOT claim an agent device_id.

A target identifies backend or a specific registered device. The transport connection is not represented in source or target.

### 4.3 Message ID and retransmission

A newly created message MUST have a new message_id. If a transport retransmits the exact same serialized message frame, it retains the same message_id. If the sender creates a new message expressing the same logical state, it uses a new message_id and preserves the relevant correlation_id or command_id in the payload.

## 5. Session establishment and version negotiation

### 5.1 Authentication precondition

The agent MUST authenticate using its device credential at the transport/session boundary before the backend accepts application messages. Device credentials MUST NOT be placed in hello payloads or routine UDCP messages.

Each registered device has its own asymmetric key pair. The private key is generated and retained on the device and MUST be stored using the strongest suitable OS-provided secure storage available. The backend stores the corresponding public key and verifies proof of possession during connection authentication. Private keys MUST never be transmitted to or stored by the backend.

Device credentials are independently revocable and rotatable. Rotation MUST establish and verify the replacement key before the old credential is retired; revocation immediately prevents new authenticated sessions and terminates an active session.

The authenticated device identity MUST match the device_id declared in hello. A mismatch terminates the session and is audited.

### 5.2 hello — agent to backend

The agent sends hello as its first application message after transport authentication.

Payload:

    {
      "device_id": "019b0000-0000-7000-8000-000000000002",
      "supported_versions": [
        { "major": 1, "min_minor": 0, "max_minor": 0 }
      ],
      "agent": {
        "name": "outpost-desktop",
        "version": "0.1.0",
        "platform": "windows",
        "architecture": "x86_64"
      },
      "capabilities": {
        "screen.capture": [1],
        "filesystem.read": [1]
      },
      "known_commands": {
        "active": [],
        "recent_terminal": []
      }
    }

Rules:

- device_id MUST match the authenticated device.
- supported_versions MUST list the major versions and supported minor range.
- capabilities maps capability identifiers to supported integer versions.
- known_commands is reconciliation metadata only. It MUST NOT be interpreted as a request to resume or repeat a command.
- The agent SHOULD include active command IDs and recent terminal command IDs/results within its 24-hour deduplication window.

### 5.3 welcome — backend to agent

The backend responds with welcome only if authentication, registration, and protocol negotiation succeed.

Payload:

    {
      "session_id": "019b0000-0000-7000-8000-000000000004",
      "selected_version": { "major": 1, "minor": 0 },
      "heartbeat_interval_ms": 30000,
      "offline_after_missed_heartbeats": 4,
      "command_policy": {
        "default_timeout_ms": 60000,
        "minimum_timeout_ms": 1000,
        "maximum_timeout_ms": 300000,
        "deduplication_retention_ms": 86400000,
        "max_active_commands": 5,
        "max_queued_commands": 20
      },
      "server_time": "2026-12-13T12:00:00Z"
    }

The backend selects the highest minor version supported by both sides for the same major version. If no common major version exists, the backend rejects the session with protocol_version_unsupported and closes the connection.

The backend may reject an agent whose required capabilities or policy baseline cannot be satisfied. Capability support is not authorization.

## 6. Presence and heartbeat

### 6.1 heartbeat — agent to backend

Sent every 30 seconds while connected.

Payload:

    {
      "sequence": 12,
      "agent_status": "ready",
      "active_command_ids": [
        "019b0000-0000-7000-8000-000000000003"
      ]
    }

sequence increases monotonically within a session. It is diagnostic and liveness metadata, not a durable global event sequence.

The backend marks a device offline after four consecutive missed heartbeat intervals (approximately 120 seconds). A heartbeat refreshes liveness; it does not replace the authenticated session.

### 6.2 presence

Presence is primarily backend state derived from authenticated connection and heartbeat observations. The backend may publish presence changes to other backend services or subscribed clients. An agent MUST NOT declare another device's presence.

Presence values: online, offline, reconnecting. Health values: healthy, degraded, unknown.

Registration state (active/revoked) and user selection are independent of presence.

## 7. Capabilities

The capabilities message payload is:

    {
      "capabilities": {
        "screen.capture": [1],
        "filesystem.read": [1]
      }
    }

The backend records the updated declaration and recomputes the intersection with server support and account policy. A capability update never grants authorization.

Capability identifiers use lowercase dot-separated names, for example filesystem.read or screen.capture. Capability versions are positive integers.

The agent advertises the capability versions it implements in hello. It MUST send a capabilities message when its supported capabilities change during a session.

### 7.1 Initial desktop operation set

The V1 functional contracts for desktop operations are maintained in [Desktop operations V1](../operations/desktop-operations-v1.md). That document defines operation behavior, local permission boundaries, confirmation policies, result expectations, and deferred platform-specific details.

The initial operation vocabulary is:

| Family             | Operations                                                                                                                    |
| ------------------ | ----------------------------------------------------------------------------------------------------------------------------- |
| System             | system.info                                                                                                                   |
| Filesystem         | filesystem.list, filesystem.read, filesystem.search, filesystem.create, filesystem.move, filesystem.rename, filesystem.delete |
| Screen and windows | screen.list, window.list, screen.capture                                                                                      |
| Process            | process.list, process.open, process.close                                                                                     |
| Network            | network.interfaces, network.connections, network.port_check, network.connectivity, network.discovery                          |

The public process namespace is process._; applications._ and processes.\* are not V1 operation namespaces.

Filesystem operations use user-authorized roots and relative paths. The user may explicitly enable broader filesystem access after a security warning in the desktop application. Screen, window, process, system, and network permissions are independently configurable as specified in the desktop operations document. Network operations additionally require an independently authorized LAN or external-network scope.

The agent advertises only operations and versions actually implemented on its platform. Capability support is not authorization. The backend and agent MUST enforce the operation and target-specific authorization policy independently.

The MCP server MUST return captured images using MCP image content rather than requiring clients to interpret an arbitrary Base64 text result. The internal UDCP image representation is transport-independent and is specified separately from the MCP result mapping.

## 8. Command model

### 8.1 command — backend to agent

Payload:

    {
      "command_id": "019b0000-0000-7000-8000-000000000003",
      "operation": "filesystem.read",
      "capability_version": 1,
      "parameters": {
        "path": "C:/Users/Public/example.txt"
      },
      "timeout_ms": 60000,
      "deadline": "2026-12-13T12:01:00Z",
      "idempotency": "not_guaranteed",
      "authorization": {
        "policy_decision_id": "019b0000-0000-7000-8000-000000000005",
        "confirmation": null
      }
    }

Rules:

- command_id is a UUIDv7 and remains stable across duplicate deliveries.
- operation identifies the capability/operation.
- parameters are validated against the operation-specific schema.
- timeout_ms is between 1,000 and 300,000 inclusive and MUST NOT exceed the account policy maximum.
- The backend computes deadline and is authoritative for expiration.
- idempotency is descriptive metadata; V1 does not promise exactly-once execution.
- authorization contains backend policy context. It is not a replacement for transport authentication.
- Commands requiring interactive approval under the effective operation policy include a non-null confirmation object as specified in section 12. Commands covered by an explicitly granted persistent policy carry the corresponding policy decision context instead.

### 8.2 Command admission and limits

Per device, the backend MUST enforce:

- at most 5 active commands;
- at most 20 queued commands.

Active means dispatched to the agent and not yet terminal, including commands awaiting acknowledgement. Queued means admitted by the backend but not yet dispatched. Implementations may apply stricter operation-specific serialization.

If a limit is exceeded, the backend rejects admission with device_command_capacity_exceeded. It MUST NOT silently discard an accepted command.

### 8.3 ack — agent to backend

Payload:

    {
      "request_type": "command",
      "command_id": "019b0000-0000-7000-8000-000000000003",
      "status": "accepted",
      "received_at": "2026-12-13T12:00:01Z",
      "reason": null
    }

request_type is command or cancellation. status is accepted or rejected. A rejection includes a structured reason. For request_type command, accepted means the agent has recorded the command and may begin execution; it does not mean the operation succeeded. For request_type cancellation, accepted means only that the cancellation request was received and will be processed; it does not prove that execution stopped.

### 8.4 command_state — agent to backend

For long-running operations, the agent may report a non-terminal state update:

    {
      "command_id": "019b0000-0000-7000-8000-000000000003",
      "status": "running",
      "updated_at": "2026-12-13T12:00:02Z"
    }

V1 defines running as the only non-terminal execution update. It does not alter the command deadline or extend the timeout. The next terminal message is result.

### 8.5 result — agent to backend

Payload:

    {
      "command_id": "019b0000-0000-7000-8000-000000000003",
      "status": "succeeded",
      "started_at": "2026-12-13T12:00:02Z",
      "finished_at": "2026-12-13T12:00:03Z",
      "output": {
        "content": "..."
      },
      "error": null
    }

Terminal statuses: succeeded, failed, cancelled.

A result MUST be terminal and MUST contain the command_id. A failed result includes a structured error. A cancelled result indicates the agent confirms cancellation; a cancellation request alone is not proof of cancellation.

The backend may mark its command record timed_out or outcome_unknown even if no terminal result arrives. The agent must not invent a successful result after its local execution state is lost.

### 8.6 Command state machine

Backend-visible states:

    created -> queued -> dispatched -> accepted -> running
       |         |          |             |          |
       +---------+----------+-------------+----------+
                              |
             +----------------+------------------+
             |                |                  |
         succeeded          failed            cancelled

Additional terminal backend states:

- timed_out: backend deadline elapsed before a terminal result was received.
- outcome_unknown: connection was lost after execution may have begun and no authoritative terminal result can be established.

Rules:

- Rejected commands terminate without execution and enter the rejected terminal state.
- An accepted acknowledgement transitions the command to accepted.
- The agent may report running through a command-state event if execution is long-running; otherwise accepted may be followed directly by result.
- Terminal states are immutable. A late result may be retained as late evidence and audited, but MUST NOT silently rewrite the response already returned to the MCP client.
- If a command expires before dispatch, the backend MUST NOT dispatch it.
- If it expires after dispatch, the backend requests cancellation when possible and records timed_out or outcome_unknown depending on available evidence.
- A timeout does not imply the operation did not occur.

### 8.7 Timeout policy

The system default command timeout is 60,000 ms. An account MAY configure its own default timeout and a lower account-specific maximum, but the global maximum is 300,000 ms. The effective default and any per-command override MUST be between 1,000 and 300,000 ms and MUST NOT exceed the account-specific maximum.

The MCP client MAY request a command timeout through the tool arguments; this field is optional. If omitted, the account default applies. If supplied, the backend validates it against the global bounds and account maximum. The backend computes the effective timeout and absolute deadline and sends both to the agent. A client request never changes account policy or raises its maximum.

The backend deadline is authoritative. The agent SHOULD stop work when the deadline is reached and MUST NOT continue initiating new side effects after expiry. Some operating-system calls may not be interruptible; such cases must be reflected as uncertain outcomes.

### 8.8 Deduplication and delivery semantics

The agent stores command IDs and execution state for 24 hours after terminal completion. The backend stores command state and deduplication metadata for the same 24-hour period. This deduplication retention is independent of the configurable security-audit retention period.

On receipt of a command ID already known:

- if it is active, the agent returns its current known state;
- if it is terminal, the agent returns the previously recorded terminal result;
- it MUST NOT execute the operation again.

A command whose deadline has already elapsed MUST be rejected even if its command ID is no longer present in the deduplication store. The same command ID with different operation or parameter content is a protocol/security violation. The agent rejects it and the backend audits it.

V1 provides duplicate-delivery protection, not exactly-once execution. A sender MUST NOT create a new command ID merely to retry an operation whose outcome is unknown. Such a retry requires an explicit new user/client decision and may repeat side effects.

## 9. Cancellation

### 9.1 cancel — backend to agent

Payload:

    {
      "command_id": "019b0000-0000-7000-8000-000000000003",
      "reason": "caller_cancelled"
    }

The agent responds with ack using request_type cancellation to indicate whether the cancellation request was accepted. A later result with status cancelled is the evidence that execution stopped. Cancellation is best-effort.

If the command is not known, the agent returns command_not_found. If it is already terminal, the agent returns the known terminal result. The backend MUST NOT report cancelled until it has evidence that the agent stopped the operation. If that evidence cannot be obtained, the state remains timed_out or outcome_unknown.

## 10. Errors

The error message type is used for protocol/session-level errors that are not a command result. Its payload is:

    {
      "code": "unsupported_message_type",
      "message": "The message type is not supported.",
      "retryable": false,
      "details": {}
    }

Command execution failures belong in result.error. Session-level errors may terminate the connection after the error is sent.
Errors use a stable machine-readable code and a safe human-readable message.

    {
      "code": "capability_not_supported",
      "message": "The selected device does not support this capability.",
      "retryable": false,
      "details": {}
    }

Minimum error codes:

| Code                             | Meaning                                     | Retryable                   |
| -------------------------------- | ------------------------------------------- | --------------------------- |
| protocol_version_unsupported     | No common protocol major version            | No                          |
| malformed_message                | Invalid JSON or envelope                    | No                          |
| unsupported_message_type         | Message type is not supported               | No                          |
| authentication_failed            | Device/session authentication failed        | No                          |
| device_revoked                   | Device registration has been revoked        | No                          |
| capability_not_supported         | Capability/version unavailable              | No                          |
| operation_not_authorized         | Backend policy denied the operation         | No                          |
| confirmation_required            | Required confirmation is absent or invalid  | No                          |
| confirmation_expired             | Confirmation expired                        | No                          |
| command_not_found                | Command ID is unknown                       | No                          |
| command_id_conflict              | Same command ID used with different content | No                          |
| command_deadline_exceeded        | Command deadline elapsed                    | No                          |
| device_command_capacity_exceeded | Active/queue limit reached                  | Yes, after capacity changes |
| invalid_parameters               | Operation parameters failed validation      | No                          |
| operation_failed                 | Device operation failed                     | Depends on operation        |
| operation_cancelled              | Operation was cancelled                     | No                          |
| internal_error                   | Unexpected internal failure                 | Possibly                    |

Error messages MUST NOT disclose credentials, tokens, secrets, private filesystem content, or internal stack traces. Retryability is advisory and never overrides command idempotency or authorization requirements.

## 11. Events

### 11.1 goodbye — either direction

A graceful session shutdown uses the following payload:

    {
      "reason": "agent_shutdown",
      "message": "User requested shutdown"
    }

reason is a stable machine-readable value. message is optional and MUST NOT contain secrets. goodbye does not cancel commands already accepted; their state is reconciled on the next session.

### 11.2 event — agent to backend

Payload:

    {
      "event_id": "019b0000-0000-7000-8000-000000000006",
      "name": "device.health_changed",
      "occurred_at": "2026-12-13T12:00:03Z",
      "data": {
        "health": "degraded"
      }
    }

Events are asynchronous observations and are not commands. Event names are namespaced. Event IDs are UUIDv7. V1 does not guarantee durable delivery or general replay of events after reconnect.

Events that affect security or command audit MUST also be persisted through the backend audit service. The event channel itself is not the audit log.

## 12. Sensitive-operation confirmation

### 12.1 Policy

The backend MUST determine the effective authorization and confirmation requirements from server-controlled account policy and the user-configured desktop operation policy. The agent and MCP client cannot downgrade or alter that policy. When the effective policy requires an interactive decision, the user must explicitly approve the exact operation before dispatch. A persistent grant may suppress repeated prompts only when the user explicitly configured that grant through the desktop application and its scope covers the exact operation and target. Persistent grants are narrow policy decisions, are revocable, and are audited; they are not blanket consent. Some actions remain subject to an explicit per-request decision regardless of broader grants, including forced process termination. See ../operations/desktop-operations-v1.md for the V1 operation-specific rules.

### 12.2 Confirmation lifecycle

1. Backend receives an operation request and resolves the selected device.
2. Backend evaluates policy and creates a confirmation request.
3. User explicitly approves or denies the exact operation.
4. Backend records the decision and binds it to the command, device, operation, and canonical parameter hash.
5. Only after approval does the backend dispatch the command with confirmation evidence.
6. Agent validates the evidence fields against the command over the authenticated backend session.
7. Backend records consumption and final command outcome.

### 12.3 Confirmation evidence in command authorization

    {
      "confirmation_id": "019b0000-0000-7000-8000-000000000007",
      "command_id": "019b0000-0000-7000-8000-000000000003",
      "decision": "approved",
      "decided_by": "user:019b0000-0000-7000-8000-000000000008",
      "decided_at": "2026-12-13T12:00:00Z",
      "expires_at": "2026-12-13T12:05:00Z",
      "device_id": "019b0000-0000-7000-8000-000000000002",
      "operation": "filesystem.delete",
      "parameters_sha256": "hex-encoded-sha256-of-canonical-parameters"
    }

The confirmation expires after 5 minutes by default, is single-use, and is valid only for the exact command and parameter hash to which the backend binds it. The backend MUST prevent reuse. The agent MUST reject missing, expired, mismatched, or denied evidence whenever the effective policy requires interactive confirmation.

The authenticated backend-to-agent channel is the trust channel for this evidence in V1. The agent does not accept confirmation claims supplied by an MCP client or arbitrary command parameter.

### 12.4 Audit record

The backend records an append-only audit event with at least:

- confirmation_id
- command_id
- account_id
- device_id
- operation
- parameters_sha256
- requested_at
- decision (approved, denied, expired, cancelled)
- decided_by (user identity when applicable)
- decided_at
- consumed_at, if consumed
- policy_decision_id
- final command outcome, when known

Audit records MUST NOT store secrets or unnecessary raw sensitive parameters. The hash is computed from the RFC 8785 JCS canonical serialization of the exact parameter object, followed by SHA-256.

Audit retention is controlled by the backend deployment environment variable OUTPOST_AUDIT_RETENTION_MS, expressed in milliseconds. The variable controls how long security-audit records are retained before scheduled expiry/deletion; it does not change command deduplication retention. For the initial deployment, configure OUTPOST_AUDIT_RETENTION_MS=604800000 (7 days). The storage implementation MUST preserve append-only behavior for records during their configured retention period and MUST restrict deletion/expiry to the retention process.

## 13. Reconnection and reconciliation

V1 does not replay a general event history and does not automatically resume in-flight commands.

On reconnect:

1. Agent re-authenticates and sends a fresh hello.
2. Backend negotiates protocol version and returns welcome.
3. Agent refreshes capabilities and current health/presence.
4. Agent reports active and recent terminal command IDs known locally.
5. Backend reconciles command records.

If the agent reports a known terminal result, the backend may attach that result as evidence to the original command record. If the agent reports a command as active but the backend deadline has elapsed, the backend requests cancellation and records the result as uncertain until authoritative terminal evidence is received.

Commands unknown to the agent are not automatically re-dispatched. Commands that may have begun but have no reliable terminal result become outcome_unknown. A new execution requires a new explicit command decision.

The backend audit history is independent of the reconnect process and is not replayed to the agent.

## 14. Transport binding: WebSocket V1

- Agent initiates an outbound authenticated WebSocket connection to Outpost Backend.
- One UTF-8 JSON object is carried in each WebSocket text frame.
- WebSocket binary frames are rejected for UDCP V1 application messages.
- Message order is preserved within one connection; no ordering is assumed across reconnects.
- WebSocket ping/pong may be used for transport diagnostics but does not replace the UDCP heartbeat.
- Connection closure is not equivalent to command cancellation.
- The adapter MUST surface send failure and connection loss to the UDCP session manager.
- The application message size limit is 1 MiB. The adapter may enforce a smaller limit but MUST NOT accept larger UDCP messages than the protocol limit.

Future transports must map the same logical envelope and payloads. Transport-specific framing, MTU, fragmentation, and connection metadata remain outside canonical payloads.

## 15. Security requirements

- Transport authentication is mandatory.
- Internet transport uses TLS.
- Device credentials are unique, revocable, and rotatable.
- Credentials never appear in hello or routine message payloads.
- Backend checks user, account membership, selected device, capability, and operation policy for every command.
- Agent validates command structure, capability version, deadline, and confirmation evidence before execution.
- Rate, size, queue, and concurrency limits are enforced.
- Operations requiring interactive approval under effective policy require explicit confirmation; persistent grants are policy-controlled and audited.
- Logs redact credentials, tokens, secrets, and private content.
- A device revoked during a session is disconnected and cannot receive new commands.

## 16. Compatibility and schema evolution

The protocol version is a major/minor pair.

- Major version changes are breaking.
- Minor version changes add backward-compatible message types or optional fields.
- Handshake selects the highest common minor version for a shared major.
- Messages MUST declare the negotiated version.
- Unknown optional fields are ignored.
- Unknown required semantics or unsupported message types are rejected.
- Capability versions evolve independently and are matched exactly.
- A new major version is required when an existing field changes meaning or a message's behavior becomes incompatible.

Every implementation MUST pass shared conformance fixtures for envelope validation, negotiation, command lifecycle, deduplication, timeout, cancellation, confirmation, and reconnect reconciliation.

## 17. V1 conformance checklist

An implementation is UDCP V1-conformant only if it:

- authenticates the device before accepting hello;
- validates the authenticated device ID against hello;
- negotiates a common protocol version;
- uses UUIDv7 for Outpost-generated IDs;
- validates canonical envelopes and message-specific payloads;
- implements 30-second heartbeat and four-miss offline detection;
- enforces capability/version and authorization checks;
- enforces 1–300 second command timeouts and backend deadlines;
- enforces 5 active and 20 queued commands per device;
- protects duplicate command IDs for 24 hours after terminal completion;
- never blindly retries commands with unknown outcomes;
- implements best-effort cancellation with truthful terminal state;
- enforces operation-bound confirmation whenever the effective policy requires interactive approval, and validates persistent policy grants otherwise;
- reconciles state after reconnect without general event replay;
- preserves semantics across transport adapters;
- redacts secrets and emits required audit records.

## 18. Remaining implementation details

The following are decided for V1:

- JSON Schema Draft 2020-12, organized by message family with shared common definitions and versioned $id values.
- RFC 8785 JCS followed by SHA-256 for confirmation parameter hashing.
- Per-device asymmetric key pairs, with private keys retained locally and public keys stored by the backend; credentials are revocable and rotatable.
- Security-audit retention controlled by OUTPOST_AUDIT_RETENTION_MS; the initial deployment target is seven days.
- System default command timeout of 60,000 ms, global maximum of 300,000 ms, and optional MCP-client timeout requests subject to account policy.

Still to be completed before implementation:

1. Exact device challenge/signature protocol, supported algorithms, enrollment, and recovery details.
2. Audit storage technology, access controls, and implementation of append-only guarantees.
3. Platform-specific operation adapters and integration tests.
4. Authorization UI integration and end-to-end verification of operation-specific confirmation policies.

Operation parameter/result schemas and initial conformance fixtures are now documented under docs/udcp/schemas/v1/. Their runtime security invariants still require semantic conformance tests beyond JSON Schema validation.
