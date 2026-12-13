# Desktop operations V1

**Status:** Functional contract and initial machine-readable V1 schemas documented; platform-specific implementation details remain pending.

This document defines the initial desktop operations exposed through MCP and executed by the local Outpost agent. MCP tool names are the public operation names. UDCP transports the same operation identifier, validated parameters, authorization context, and result independently of transport.

## 1. Common execution rules

- The backend authorizes each operation for the authenticated user, account, selected device, operation, target, and applicable scope.
- The desktop agent independently enforces local permissions and operating-system access. Capability advertisement is not permission.
- The agent validates all target identifiers again immediately before acting; names and PIDs alone are not stable identities.
- Results report partial availability and per-item errors rather than inventing inaccessible information.
- Sensitive decisions are audited. Confirmation decisions are bound to the operation, target device, and canonical parameter hash, are single-use when applicable, and expire after five minutes by default.
- The user configures operation permissions and confirmation behavior in the desktop application. A client cannot grant itself permission by adding a parameter.
- The public MCP result uses native MCP content types where available. In particular, captured images are returned as MCP image content, not as an arbitrary Base64 text field.

## 2. Filesystem

### 2.1 Access roots

The default access model is restricted to directories explicitly authorized by the user in the desktop application. Each authorized root has an opaque root_id, a display name, and operation permissions. All operation paths are relative to that root.

The user may instead grant access to the filesystem accessible to their operating-system account. Enabling this broader mode requires a prominent security warning in the desktop application and explicit user approval. It does not bypass operating-system permissions or elevate the agent. Even in this mode, operations continue to use root_id and relative paths.

The agent MUST normalize and validate paths locally, prevent traversal outside the authorized root, and account for symlinks and platform-specific reparse mechanisms. A root_id is an authorization handle, not a secret.

### 2.2 Operations

| Operation         | Functional contract                                                                                                                                                                                                             |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| filesystem.list   | List entries in a directory, with useful metadata and bounded pagination.                                                                                                                                                       |
| filesystem.read   | Read UTF-8 text; support bounded partial reads using offset and limit. Small binary files may be returned as Base64 only within the UDCP message-size limit. Large-file transfer is deferred to a dedicated transfer mechanism. |
| filesystem.search | Search within an authorized root and path, with query and optional filters.                                                                                                                                                     |
| filesystem.create | Create a file (optional initial content) or directory. Optional create_parents creates missing parent directories. Never overwrite an existing destination implicitly.                                                          |
| filesystem.move   | Move a file or directory between paths permitted by the applicable root/access policy. Do not overwrite an existing destination by default.                                                                                     |
| filesystem.rename | Rename a file or directory. Do not overwrite an existing destination by default.                                                                                                                                                |
| filesystem.delete | Delete a file or directory. Recursive deletion must be explicit in the request and clearly represented in the confirmation details.                                                                                             |

All paths are relative to root_id; absolute paths supplied by a client are rejected. Cross-root moves are supported when both source and destination roots are authorized for the relevant operation; the request identifies each root separately and the agent validates both sides before moving. The operation must not leave an implicit overwrite or partial-success ambiguity. No operation may escape the effective authorized scope.

### 2.3 Filesystem permissions and confirmations

Permissions are granted per authorized root and operation. Listing, reading, and searching do not require per-call confirmation once their permissions are granted.

Creation follows the user's configured permission for that root. Move, rename, and delete require confirmation by default. The user may configure confirmation separately for each directory/root policy, including disabling repeated confirmation for a designated working directory. The configuration is enforced locally by the agent and cannot be overridden by an MCP request.

Deletion confirmation is enabled by default. The confirmation must identify the target and whether deletion is recursive. The user may explicitly disable confirmation for a particular directory policy; this exception must be visible in desktop settings. Recursive deletion must never be inferred from a path or wildcard.

## 3. Screen and windows

### 3.1 Operations

| Operation      | Functional contract                                                                                                                                                                    |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| screen.list    | Enumerate displays with identifiers, primary status, bounds, resolution, scale/orientation when available.                                                                             |
| window.list    | Enumerate available windows with an agent-session identifier, title, owning application/process metadata, visibility/minimized/maximized state, and associated display when available. |
| screen.capture | Capture the primary display by default, a selected display, or a selected window.                                                                                                      |

Window and display identifiers are runtime handles, not permanent identifiers. The agent MUST revalidate a target immediately before capture; a closed or replaced window produces a precise error rather than capturing a different window.

screen.capture accepts a target selector (primary, display, or window), an output format (PNG or JPEG), and optional maximum dimensions. If no target is provided, the primary display is selected. The result includes the captured target, actual dimensions, format, and capture timestamp.

### 3.2 Image delivery

The agent-to-backend result carries image data through the UDCP representation selected for the implementation. At the MCP boundary, the backend MUST translate it into the MCP image content type supported by the MCP tool result. It MUST NOT expose the image solely as a Base64 text blob when native image content is supported. Large image transport may use the future dedicated transfer mechanism while preserving the same MCP image result semantics.

### 3.3 Permissions and confirmation

screen.list, window.list, and screen.capture have independent permissions and independent settings. Permission to enumerate displays does not grant permission to enumerate windows or capture images.

The user may configure screen.capture to require approval for each request or to run without repeated per-capture approval after granting persistent permission in the desktop application. The persistent choice is revocable at any time. The capture operation and its outcome remain auditable. The client cannot enable persistent permission.

## 4. Process management

The public operation namespace is process._, not applications._.

### 4.1 Operations

| Operation     | Functional contract                                         |
| ------------- | ----------------------------------------------------------- |
| process.list  | List running processes and available metadata.              |
| process.open  | Start an application or executable through the local agent. |
| process.close | Close one or more identified processes.                     |

process.list may return PID, executable/name, executable path when accessible, start time, parent PID, status, whether the agent created the process, a process identity token, listening TCP/UDP endpoints (protocol, address, port), and active network connections when accessible. The agent reports when OS permissions make network/process metadata partial or unavailable. Process identity must distinguish PID reuse; use at least PID plus creation/start identity or an equivalent OS process handle-derived identity.

process.list supports filtering by available process attributes, including name, PID, owner, and status where the platform exposes them.

process.open starts the requested executable/application directly (never through a shell) and returns the resulting process identity and available launch metadata. It is governed by its own configurable permission. Arguments are a separate array; arbitrary environment overrides are not supported in V1.

### 4.2 process.close behavior

process.close accepts a list of process identities. The agent verifies each identity immediately before acting.

- Processes created by the Outpost agent may be closed normally without a separate user permission.
- Processes not created by the agent require user authorization by default.
- If origin cannot be established reliably, treat the process as externally owned.
- Normal close requests graceful application termination.
- The optional force_close boolean requests forced termination directly, without requiring a preliminary normal-close attempt or a second tool call.
- force_close does not bypass authorization. Forced termination requires explicit authorization, including for agent-created processes.
- The agent reports a result per process; one failure does not conceal the outcomes for other entries.

For external processes, authorization may be granted once for the current request, remembered for a specific verified process identity, or configured globally for normal closure of external processes. Global permission does not silently authorize forced termination.

When multiple processes require approval, the desktop application presents one grouped confirmation. The user may select â€œapply the same decision to all processes concerned,â€ mirroring the familiar batch-confirmation pattern. Without that choice, the decision applies only to the selected process. Existing permissions are evaluated individually before constructing the group. A grouped decision is not automatically persistent; persistence must be explicitly selected and its scope shown.

## 5. System information

### 5.1 Operation

system.info returns system information. Its optional sections parameter selects one or more categories. If omitted, all categories are returned.

Supported sections:

- os: operating-system name, version/build/edition when available, kernel version, host name, and uptime.
- hardware: CPU model, physical/logical core counts, machine manufacturer/model when available, and system/process architecture.
- memory: physical and virtual memory totals, available and used amounts when available.
- storage: accessible volumes, capacity, used/free bytes, filesystem, and mount point/drive letter.
- resources: current CPU and memory utilization, system load where supported, and process count.
- outpost: agent version, supported UDCP protocol version, backend connection state, and registered device identifier.
- network: locally listening TCP/UDP ports, local addresses, and best-effort owning process identity.

Memory and storage quantities are expressed in bytes; durations in seconds; percentages in the range 0â€“100. Unavailable or inaccessible values are null or explicitly marked unavailable, never fabricated. Platform-dependent metrics include availability/measurement metadata where useful.

### 5.2 Permission

system.info has its own configurable permission, independent of Filesystem, Process, Screen, and Network. It is read-only but may disclose host and hardware details. The user may grant or revoke it in the desktop application.

## 6. Network

Network operations are sensitive and are disabled until explicitly authorized in the desktop application. Permissions are independent per operation and per scope.

### 6.1 Operations

| Operation            | Functional contract                                                                                                 |
| -------------------- | ------------------------------------------------------------------------------------------------------------------- |
| network.interfaces   | Enumerate network interfaces, addresses, state, and relevant local configuration.                                   |
| network.connections  | Enumerate active network connections where the OS exposes them.                                                     |
| network.port_check   | Check whether a specified local or remote port is listening/reachable, according to the requested target and scope. |
| network.connectivity | Test connectivity to a specified host/service.                                                                      |
| network.discovery    | Discover devices within an explicitly permitted local network range.                                                |

### 6.2 Scope permissions

Each network operation is subject to both its operation permission and a separate scope permission:

- LAN scope: local network interfaces, directly connected local subnets, and explicitly approved additional private/local ranges.
- External scope: hosts and services outside the local network, including Internet destinations.

Granting LAN access does not grant external-network access. Granting external access does not grant LAN discovery. A request must satisfy both the operation and scope policies.

### 6.3 Discovery boundaries

By default, network.discovery is limited to the directly connected local subnet selected by the user or determined from the active interface. Additional subnets may be supplied explicitly in CIDR notation and require explicit authorization for the requested range. A range approval may be configured as one-time or persistent according to desktop policy.

Discovery must have configurable safety limits for maximum target range/host count, execution deadline, and probe concurrency. The desktop confirmation must show the exact target range(s) and scope before authorization. Numeric defaults and probe constraints are specified in technical-constraints-v1.md. Discovery is not a general-purpose Internet scanner.

### 6.4 Result semantics

Network results identify the interface/scope and target that were examined, the test performed, timestamps, and per-target outcomes. Permission limitations and inaccessible data are reported as partial results. The agent must not imply that a host is absent solely because a probe was filtered, timed out, or blocked.

## 7. Permission and confirmation summary

| Operation                            | Permission boundary                                    | Default confirmation behavior                                          |
| ------------------------------------ | ------------------------------------------------------ | ---------------------------------------------------------------------- |
| filesystem.list/read/search          | Authorized root                                        | No per-call confirmation                                               |
| filesystem.create                    | Authorized root                                        | According to root policy                                               |
| filesystem.move/rename/delete        | Authorized root and target                             | Required by default; configurable per directory/root policy            |
| screen.list                          | Independent screen permission                          | Configurable                                                           |
| window.list                          | Independent window permission                          | Configurable                                                           |
| screen.capture                       | Independent capture permission                         | Per-request approval or persistent no-repeat-approval mode             |
| process.list                         | Process permission                                     | Configurable                                                           |
| process.open                         | Process launch permission                              | Configurable; persistent grant may be provided by desktop policy       |
| process.close, agent-created, normal | Verified agent ownership                               | No separate permission                                                 |
| process.close, external, normal      | Process-close permission                               | Approval by default; one-time, per-process, or global persistent grant |
| process.close, any, forced           | Forced-termination permission                          | Explicit authorization required                                        |
| system.info                          | Independent system-info permission                     | Configurable                                                           |
| network.\*                           | Operation permission AND LAN/external scope permission | Explicitly configurable; no implicit network grants                    |

## 8. Deferred implementation details

Machine-readable parameter/result schemas and initial conformance fixtures are now maintained under ../udcp/schemas/v1/. Initial numeric limits, defaults, image payload constraints, and network probing boundaries are fixed in technical-constraints-v1.md.

Still pending before implementation are platform-specific display/window/process identity APIs, the exact OS permission and authorization UI integration, device challenge/signature implementation details, audit storage/access-control implementation, and platform-specific integration tests. These implementation details must preserve the functional and security rules in this document.

## Related documents

- technical-constraints-v1.md
- ../udcp/schemas/v1/README.md

- ../udcp/specification-v1.md
- ../security/security-model.md
- ../architecture/system-architecture.md
