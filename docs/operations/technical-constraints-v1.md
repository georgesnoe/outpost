# Desktop operation technical constraints V1

**Status:** Defined V1 implementation baseline, pending final review before implementation. These values are protocol defaults and upper bounds, not promises that every operating system exposes every field.

## 1. Common limits

- All operation parameters and results are validated against the Draft 2020-12 schemas in `../udcp/schemas/v1/operations/`.
- The default command timeout is 60,000 ms; the global maximum is 300,000 ms. Account policy may lower both. An MCP client may request a shorter or longer timeout within the account's allowed maximum.
- The UDCP application message limit remains 1 MiB. Inline binary payloads are capped at 512 KiB before Base64 expansion.
- Collections use opaque pagination cursors. A cursor is bound to the device, operation, query/filter set, and authorization scope; it expires after five minutes and cannot be reused with different filters.
- Default list page size is 100; maximum page size is 500 unless an operation schema defines a smaller or larger bound.
- Timestamps are UTC RFC 3339 strings ending in `Z`; byte quantities are integers; durations are milliseconds unless the field name explicitly says seconds.

## 2. Filesystem

- Paths are UTF-8 strings using `/` separators, relative to a root_id. Empty path denotes the root. Absolute paths, drive prefixes, UNC paths, NUL bytes, and parent traversal segments are rejected.
- The agent resolves each path against an opened/authorized root and verifies the resolved target remains inside that root. Symlinks/reparse points are not followed outside the root. A check-then-open race must be mitigated with handle-relative OS APIs where available.
- `filesystem.list`: default limit 100, maximum 500; hidden entries are excluded by default.
- `filesystem.read`: offset is a byte offset; limit defaults to 524,288 bytes and cannot exceed that. Text is UTF-8. If the requested range is not valid UTF-8, the agent returns binary Base64 only when the selected range is at most 512 KiB. Larger content requires the future transfer channel.
- `filesystem.search`: V1 searches entry names only (not file contents), defaults to case-insensitive matching, excludes hidden entries, and returns at most 100 matches by default / 1,000 maximum. It never follows directory symlinks outside the root.
- `filesystem.create`: file content is UTF-8 and limited to 512 KiB. `create_parents` defaults to false. Existing entries are never overwritten.
- `filesystem.move` and `filesystem.rename`: existing destinations cause a conflict. Same-volume moves should use the OS atomic rename primitive. Cross-volume moves use copy, verify, then delete source; on failure, source is retained and any partial destination is reported/cleaned best-effort. Both roots must be authorized for cross-root moves.
- `filesystem.delete`: recursive defaults to false. The confirmation summary includes root display name, relative path, entry type, and whether recursion is requested. The user's per-directory confirmation policy is evaluated locally.

## 3. Screen and windows

- `screen.list` and `window.list` identifiers are opaque and valid only for the current agent session. They must be revalidated before capture.
- `window.list` defaults to including minimized windows and excluding untitled windows; maximum 1,000 entries.
- `screen.capture`: default target is the primary display; default format PNG; JPEG quality defaults to 85. Maximum requested dimensions are 7,680 × 4,320.
- The agent downsizes/re-encodes as needed to keep the inline image at or below 512 KiB. If it cannot produce a useful image within that limit, it returns `image_too_large` with guidance to lower dimensions or choose JPEG. The future transfer channel may remove this inline cap without changing MCP's image-content result.
- UDCP V1 carries inline image bytes as Base64 with explicit media type and byte length. Backend converts them to native MCP image content. MCP clients must not be given Base64 text as the only image representation.
- `screen.capture` is visible in the local audit/activity UI. Per-request approval is the default; a persistent no-repeat-approval grant may be enabled and revoked in desktop settings.

## 4. Processes

- Process identity is the pair of PID and OS creation/start identity (or a stronger OS handle-derived identity). PID alone is never accepted for a close request.
- `process.list` defaults to 100 entries and has a maximum of 5,000. Network endpoint metadata is best-effort; inaccessible fields produce partial results rather than empty claims.
- Listening endpoints identify protocol, local address, and port. UDP endpoints are reported as bound/listening sockets; they are not described as TCP-style established listeners.
- `process.open` launches an executable directly; it MUST NOT invoke a shell or interpret a command string. Arguments are a separate array. Custom environment overrides are not part of V1. The executable and working directory must be accessible to the logged-in OS account.
- `process.close` accepts 1–100 process identities. `force_close` defaults to false and applies to every item in that request. Each result is reported independently.
- Normal close requests graceful termination. Forced close terminates immediately and always requires a fresh explicit per-request approval, including for agent-owned processes.
- External-process normal-close grants may be one-time, per verified process identity, or global. The group confirmation UI has an explicit “apply the same decision to all processes concerned” option. Grouping a decision does not make it persistent unless the user separately chooses a persistent scope.

## 5. System information

- `system.info` with no `sections` returns all seven sections. An explicitly supplied array must contain at least one unique section.
- CPU utilization is a short-window sample (250 ms where supported); the result includes a measurement timestamp. Unsupported metrics are null, not zero. The `network` section includes locally listening TCP/UDP ports with local address and best-effort owning process identity.
- Storage and memory quantities are bytes. Uptime is seconds. Percentages are in the inclusive range 0–100.
- Hostname, hardware model, volume names, and device identifiers are disclosed only when `system.info` permission is granted.

## 6. Network

- Every network operation requires its own operation permission and a scope permission. Scope is `lan` or `external`; interfaces and discovery are LAN-only. A scope grant does not imply another operation grant.
- `network.interfaces` returns local interface configuration only. `network.connections` requires an explicit scope and returns only matching local/remote endpoints.
- V1 port checks and connectivity tests use TCP. UDP reachability and ICMP echo are intentionally excluded because a lack of response is not reliable evidence of unavailability.
- `network.port_check` timeout defaults to 1,500 ms, range 100–5,000 ms. `network.connectivity` timeout defaults to 3,000 ms, range 100–10,000 ms.
- DNS resolution is enabled by default for hostname targets. DNS lookups are network activity and are covered by the same scope authorization.
- `network.discovery` is LAN-only. With no CIDR, the agent selects the directly connected subnet on the selected interface. If that subnet contains more than 256 usable targets, discovery fails with `range_too_large`; the caller must supply a narrower CIDR.
- Explicit discovery CIDRs must be within private/local unicast space and contain at most 256 addresses. For IPv4 the broadest accepted prefix is /24; for IPv6 it is /120. Multicast, broadcast, unspecified, and loopback ranges are rejected.
- Discovery defaults: maximum 256 targets, 30,000 ms deadline, concurrency 32, probe timeout 1,500 ms. Hard maxima are the same as the schema bounds. The result reports scanned_count and partial status.
- No port probes are performed by default. If the caller supplies up to 16 TCP ports, each target is checked only on those ports. This remains subject to the explicit `network.discovery` permission and LAN range approval.
- Additional CIDR ranges require a visible confirmation showing the exact range. A persistent range grant is separately configurable and revocable.

## 7. Error semantics

Stable operation error codes include: `invalid_parameters`, `permission_denied`, `confirmation_required`, `target_not_found`, `target_identity_mismatch`, `path_outside_root`, `destination_exists`, `unsupported_format`, `image_too_large`, `range_too_large`, `network_scope_denied`, `deadline_exceeded`, and `operation_failed`.

Errors must not disclose private file content, credentials, tokens, or stack traces. Partial results carry explicit `partial` indicators and per-item outcomes where relevant.

## 8. Schema and fixture contract

The operation schemas define parameter/result shapes. JSON Schema validation is necessary but insufficient for security. Runtime conformance tests must additionally verify path confinement, root authorization, process identity revalidation, confirmation binding and persistence scopes, network scope/range enforcement, deadlines, and partial-result semantics.
