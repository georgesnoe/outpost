import { defineHandler } from "nitro";
import { auth } from "~/utils/auth";

/**
 * Better Auth is mounted at /api/auth. For an issuer with that path, RFC 8414
 * path-insertion discovery uses /.well-known/{metadata-name}/api/auth. Keep
 * the historical root aliases as well, and pass protected-resource metadata
 * paths through unchanged so the MCP plugin can answer them itself.
 */
const DISCOVERY_ALIASES = new Map<string, string>([
  [
    "/.well-known/oauth-authorization-server",
    "/api/auth/.well-known/oauth-authorization-server",
  ],
  [
    "/.well-known/oauth-authorization-server/api/auth",
    "/api/auth/.well-known/oauth-authorization-server",
  ],
  [
    "/.well-known/openid-configuration",
    "/api/auth/.well-known/openid-configuration",
  ],
  [
    "/.well-known/openid-configuration/api/auth",
    "/api/auth/.well-known/openid-configuration",
  ],
]);

export default defineHandler(async (event) => {
  const original = new URL(event.req.url);
  const pathname = original.pathname.replace(/\/+$/, "") || "/";
  const path = DISCOVERY_ALIASES.get(pathname) ?? pathname;
  const url = new URL(`${path}${original.search}`, original.origin);

  return auth.handler(new Request(url, event.req));
});
