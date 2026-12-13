# ADR-0001 — MCP and UDCP boundaries

**Status:** Proposed  
**Date:** 2026-12-13

## Context

Outpost must expose tools to AI clients and communicate with desktop agents. These boundaries have different participants and security requirements.

## Decision

MCP is the AI-facing protocol for tool discovery and invocation. UDCP is Outpost's internal protocol for device identity references, presence, capabilities, commands, acknowledgements, results, errors, cancellation, and events.

UDCP does not replace MCP. MCP does not define the internal device transport or command envelope.

## Consequences

- MCP calls are mapped to authorized UDCP operations by the backend.
- UDCP is independent of AI vendor and MCP client.
- Device transports can evolve without redefining the AI-facing protocol.
- User authorization context must be safely propagated to each device operation.
