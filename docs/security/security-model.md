# Security model

**Status:** Initial requirements — core authorization principles accepted; detailed controls pending.

## Outpost account authentication

The Outpost human account supports:

- Email address and password.
- Federated sign-in through Google, GitHub, and Microsoft.

Federated sign-in authenticates the human to Outpost; it is separate from the OAuth authorization flow used by an MCP client to obtain access to the protected MCP resource. Where supported by the identity provider, use OpenID Connect for identity assertions and account linking. Account linking MUST verify control of both identities and prevent accidental takeover or duplicate-account confusion.

Passwords MUST be stored using a modern password-hashing function with per-password salts and appropriate work factors; plaintext passwords MUST never be stored or logged.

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
- Configure audit retention through OUTPOST_AUDIT_RETENTION_MS (milliseconds). The initial deployment configuration is seven days (604800000 ms); the configured period is independent of the 24-hour command deduplication window.
- Give each desktop agent a unique asymmetric key pair. Keep the private key on the device in OS-provided secure storage, store only the public key on the backend, and support credential rotation and revocation.

The precise list of operations requiring confirmation will be defined in the operation/capability policy. Filesystem deletion is already classified as sensitive and always requires explicit confirmation. The policy must also distinguish ordinary read operations, modifications with possible side effects, and sensitive or privileged operations. Sensitive operations cannot be downgraded to silent execution merely by broad account-level consent.

## Command safety and reliability

- Every command has a UUIDv7 identifier.
- The backend and agent retain command state and deduplication records for 24 hours after terminal state. This is independent of security-audit retention.
- Default timeout is 60 seconds, configurable by the account owner from 1 to 300 seconds; the global maximum is 300 seconds. MCP clients may optionally request a timeout within the account policy.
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
