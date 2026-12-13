# Security model

**Status:** Initial requirements — core authorization principles accepted; detailed controls pending.

## Assets

- User accounts and memberships.
- OAuth authorization codes, access/refresh tokens, and client registrations.
- Device credentials and private keys/secrets.
- Device presence, selection, capabilities, and connection metadata.
- Command payloads and results.
- Files accessed through device tools.
- User confirmations and audit records.

## Principals and credential domains

| Principal       | Meaning                                       | Credential                      |
| --------------- | --------------------------------------------- | ------------------------------- |
| Human user      | Outpost account member                        | Account authentication/session  |
| MCP client      | AI application acting with user authorization | OAuth client identity and token |
| Desktop agent   | Registered computer process                   | Device-specific credential      |
| Backend service | Trusted Outpost component                     | Service identity                |

A human login does not automatically authorize an MCP client. An MCP token does not authenticate a desktop agent. A connected device is not automatically authorized for every operation.

## Trust boundaries

1. AI client to MCP resource server: OAuth-protected HTTP.
2. Outpost OAuth authorization server to MCP resource server: token issuance, metadata, and validation trust.
3. Backend to desktop agent: authenticated UDCP connection.
4. Desktop agent to local operating system: local execution boundary.
5. Backend instances to shared coordination/storage: internal service boundary.

## Authorization principles

- Deny by default and apply least privilege.
- Validate token issuer, resource/audience, expiry, and scopes.
- Check membership and device-level access on every operation.
- Enforce selected-device policy on the backend.
- General consent to access a computer is not blanket permission for all operations.
- Certain sensitive/high-impact operations always require explicit confirmation, even if general access has already been granted.
- Bind confirmation to the exact command, target device, operation, and canonical parameter hash; expire it after 5 minutes by default and prevent reuse.
- The backend MUST NOT dispatch a sensitive command before approval.
- The agent MUST reject sensitive commands with missing, expired, denied, or mismatched confirmation evidence.
- Audit confirmation request, decision, consumption, and final outcome in append-only records while redacting secrets and unnecessary private content.

The precise list of operations requiring confirmation will be defined in the operation/capability policy. At minimum, the policy must distinguish ordinary read operations, modifications with possible side effects, and sensitive or privileged operations. Sensitive operations cannot be downgraded to silent execution merely by broad account-level consent.

## Command safety and reliability

- Every command has a UUIDv7 identifier.
- The backend and agent retain command state and deduplication records for at least 24 hours after terminal state.
- Default timeout is 10 seconds, configurable by the account owner from 1 to 300 seconds.
- Per-device command admission is limited to 5 active and 20 queued commands.
- The backend computes the authoritative deadline.
- On timeout, the backend reports timed_out or outcome_unknown as appropriate. If delivery or execution may already have occurred, the result must communicate that the real-world outcome may be unknown.
- Do not automatically repeat a command with an unknown outcome. UDCP V1 does not promise exactly-once execution.
- The agent heartbeat interval is 30 seconds; four consecutive missed heartbeats cause the backend to mark the device offline.
- Reconnect performs state reconciliation but no general event replay or automatic command resumption.

## Threats for detailed design

Stolen/replayed tokens; OAuth redirect manipulation, CSRF, code injection and mix-up; malicious MCP clients; stolen/cloned device credentials; cross-account routing; replayed or duplicated commands; command injection; compromised desktop agent; unauthorized or spoofed confirmations; denial of service; leakage through logs and errors.

## Required mitigations

PKCE S256 for public clients; strict redirect URI matching; transaction-bound state; resource-bound tokens; narrow scopes; short-lived access tokens; secure refresh-token handling; per-device revocable credentials; TLS on Internet transports; per-user/device/operation authorization; explicit confirmation for sensitive operations; deadlines, size/concurrency/rate limits and deduplication; append-only audit evidence and secret redaction.

## Protocol reference

The normative command, timeout, deduplication, confirmation, and reconnect rules are defined in ../udcp/specification-v1.md.

## References

- MCP Authorization: https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization
- OAuth 2.0 Security BCP, RFC 9700: https://www.rfc-editor.org/rfc/rfc9700
- Protected Resource Metadata, RFC 9728: https://www.rfc-editor.org/rfc/rfc9728
- Authorization Server Metadata, RFC 8414: https://www.rfc-editor.org/rfc/rfc8414
