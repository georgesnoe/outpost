# ADR-0004 — OAuth authorization for MCP

**Status:** Accepted  
**Date:** 2026-12-13

## Context

The remote MCP endpoint exposes user-specific computers and potentially sensitive operations. It must not be anonymously accessible. AI clients need a standard authorization flow and discoverable metadata.

## Decision

Outpost Backend itself fulfills both logical roles:

1. **OAuth Authorization Server** — handles authorization flows, issues and manages tokens, and publishes authorization metadata.
2. **MCP Protected Resource Server** — exposes the MCP endpoint, validates access tokens, enforces authorization, and serves MCP requests.

These are logical responsibilities within Outpost's backend architecture; they do not require separate microservices. A third-party authorization server is not a prerequisite for V1.

The Outpost MCP endpoint is an OAuth-protected HTTP resource. Its implementation follows the current MCP authorization specification, which uses an OAuth 2.1 security profile built on OAuth 2.0 standards. In product language this is OAuth 2.0 authorization; implementation must follow the MCP profile rather than invent a proprietary bearer-token scheme.

Requirements:

- OAuth 2.0 Protected Resource Metadata (RFC 9728).
- Outpost Authorization Server Metadata (RFC 8414) and/or OpenID Connect Discovery as allowed by the MCP specification.
- Authorization Code flow with PKCE S256 for public clients.
- Exact redirect URI validation and transaction-bound state.
- Resource/audience binding.
- Short-lived access tokens and least-privilege scopes.
- Secure refresh-token handling and revocation if refresh tokens are issued.
- Validate issuer, audience/resource, expiry, token integrity or introspection result, and scopes.
- Do not use the Resource Owner Password Credentials or Implicit grants.
- Do not assume a desktop MCP client is confidential merely because it is a desktop application.
- Return an appropriate 401 challenge and expose protected-resource discovery metadata.

## Outpost human account authentication

A human signs in to Outpost using email/password or federated sign-in through Google, GitHub, or Microsoft. This is the account authentication layer and is distinct from the OAuth authorization flow through which an MCP client obtains access to Outpost's protected MCP resource. Federated identity should use OpenID Connect where available. The backend remains Outpost's OAuth Authorization Server for MCP clients.

## Three distinct identities

1. Outpost user account: human who owns or has access to devices.
2. OAuth client: AI application obtaining permission to call the MCP resource.
3. Device identity: registered computer running the desktop agent.

An MCP access token is not a desktop-agent credential. Device connection credentials are provisioned, rotated, and revoked independently.

Scopes authorize broad MCP capabilities. Backend policy must additionally check account membership, device ownership/access, selected-device policy, and operation-specific restrictions. A valid token is not blanket permission to execute every operation on every device.

## Remaining implementation decisions

- Support Client ID Metadata Documents, Dynamic Client Registration, or both, according to target client compatibility?
- Exact scope vocabulary and consent experience?
- Token format and validation strategy?
- Which operations require step-up authorization or per-operation user confirmation?

## References

- MCP Authorization: https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization
- OAuth 2.0 Security BCP, RFC 9700: https://www.rfc-editor.org/rfc/rfc9700
- Protected Resource Metadata, RFC 9728: https://www.rfc-editor.org/rfc/rfc9728
- Authorization Server Metadata, RFC 8414: https://www.rfc-editor.org/rfc/rfc8414
