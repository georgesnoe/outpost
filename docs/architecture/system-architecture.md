# System architecture

**Status:** Proposed — core architectural decisions accepted; implementation details pending.

## Context

A user's computer is not hosted in the cloud. It runs the Outpost Desktop Agent locally and establishes an outbound authenticated connection to Outpost Backend. The backend exposes an MCP endpoint to AI clients and routes authorized operations to the selected device.

## Architecture

    AI client
       |
       | MCP over Streamable HTTP
       v
    Outpost MCP Protected Resource Server
       |                         |
       |                         | validates access tokens
       |                         v
       +---------------- Outpost OAuth Authorization Server
       |
       v
    Outpost Backend: account policy, device registry, selection, presence, routing
       |
       | UDCP JSON messages over initial WebSocket transport
       v
    Outpost Desktop Agent
       |
       v
    Local operating system and resources

The MCP Protected Resource Server and OAuth Authorization Server are two logical roles fulfilled by Outpost Backend. They do not imply separate deployable services.

## Responsibilities

### MCP boundary

- Advertise Outpost tools and receive tool calls.
- Authenticate requests using OAuth access tokens issued by Outpost.
- Apply the authenticated user's authorization context.
- Return structured results and protocol errors.

### Account authentication

- Authenticate Outpost users with email/password or federated sign-in through Google, GitHub, and Microsoft.
- Keep human account authentication separate from MCP client authorization and device authentication.

### OAuth boundary

- Act as Outpost's OAuth Authorization Server.
- Publish the metadata required for MCP authorization discovery.
- Authorize MCP clients and issue, validate/coordinate, refresh, and revoke tokens as applicable.
- Keep OAuth client identity distinct from the Outpost user and registered device identities.

### UDCP boundary

- Identify registered devices independently from their live connections.
- Report presence, health, and capabilities.
- Resolve and validate the selected target device.
- Carry commands, acknowledgements, results, errors, cancellation, confirmations, and events.
- Preserve the same JSON message semantics across all transports.
- Enforce command correlation, deduplication, deadlines, and reconnect reconciliation.

### Backend logical components

- MCP protected resource server.
- OAuth authorization server.
- Account and membership service.
- Device registry and credential lifecycle.
- Presence and health service.
- Device selection service.
- UDCP router and command lifecycle manager.
- Capability and operation policy service.
- Confirmation and audit service.

These are logical responsibilities, not a requirement to split the first release into microservices.

## Device state and selection

Registration, connectivity, health, and selection are separate concepts:

- Registration: pending, active, revoked.
- Connectivity: online, offline, reconnecting.
- Health: healthy, degraded, unknown.
- Selection: selected for the current user or request context, or not selected.

The desktop agent sends a heartbeat every 30 seconds. The backend marks the device offline after four consecutive missed heartbeats (approximately 120 seconds). Reconnection requires authentication and a new UDCP handshake, followed by capability and command-state reconciliation. V1 does not generally replay missed events or automatically resume in-flight commands.

Before routing a command, the backend MUST verify the MCP token, resolve its user, check account/device permissions, identify the selected target, ensure the device is active and reachable, and verify the requested capability and exact capability version.

The backend MUST NOT silently route a command to a different computer when the selected device is unavailable.

## Command flow

    AI client     -> MCP: tool call with Outpost OAuth access token
    MCP           -> backend policy: authenticated user + requested operation
    backend       -> device selection: resolve target and validate presence/capability
    backend       -> confirmation: request explicit approval when effective operation policy requires it
    backend       -> desktop agent: UDCP command with unique command ID and deadline
    desktop agent -> operating system: execute permitted operation
    desktop agent -> backend: UDCP acknowledgement and result/error
    backend       -> audit: persist security-relevant decision and outcome
    backend       -> MCP -> AI client: tool result

UDCP V1 uses UUIDv7 identifiers, a 60-second system-default command timeout, a 300-second global maximum, and optional MCP-client timeout requests subject to account policy. Each device allows at most 5 active and 20 queued commands. Command deduplication retention is 24 hours; security-audit retention is independently configured through OUTPOST_AUDIT_RETENTION_MS (milliseconds). The backend computes the authoritative deadline.

An acknowledgement is not proof of completion. Since a lost response does not prove that execution did not occur, V1 does not blindly retry commands with an unknown outcome and does not promise exactly-once execution.

Operations requiring interactive approval under the effective operation policy require explicit, operation-bound confirmation. Explicitly configured persistent grants may suppress repeated prompts only within their defined scope; they are revocable and audited. Forced process termination always requires explicit authorization. Confirmation is single-use, expires after 5 minutes by default, and is audited. See ../operations/desktop-operations-v1.md for operation-specific rules.

## Deployment constraints

- The desktop agent initiates outbound connectivity; users do not need inbound port forwarding, a public IP, or a Cloudflared tunnel.
- Backend instances MUST NOT rely solely on process-local memory for device presence or socket routing. Shared coordination is required when requests and device connections can reach different instances.
- Bulk file bytes are out of scope for ordinary MCP payloads and the command channel. File transfer requires a separate design.

## Initial release non-goals

Mobile, Bluetooth, direct LAN transport, remote desktop video, bulk file transfer, automatic resumption of in-flight commands, general durable event replay, and arbitrary unaudited shell execution are not part of the first backend milestone.

## Protocol reference

The normative UDCP V1 application contract is maintained in ../udcp/specification-v1.md. Transport adapters MUST preserve that contract.
