import { betterAuth } from "better-auth";
import { drizzleAdapter } from "better-auth/adapters/drizzle";
import { jwt } from "better-auth/plugins";
import { cimd } from "@better-auth/cimd";
import { fetchClientMetadataResource } from "@better-auth/cimd/node";
import { mcp } from "@better-auth/mcp";
import { appConfig } from "~/config";
import { db } from "~/db";
import { relations, tables } from "~/db/schema";

if (
  appConfig.secret.startsWith("outpost-development") &&
  process.env.NODE_ENV === "production"
) {
  console.warn(
    "[auth] using the development secret; set `secret` in config.json.",
  );
}

/** Public identifier of this MCP protected resource. */
export const MCP_RESOURCE = appConfig.mcpResourceUrl;

/** Better Auth instance using the Drizzle SQLite adapter and MCP OAuth provider. */
export const auth = betterAuth({
  appName: "Outpost",
  secret: appConfig.secret,
  baseURL: appConfig.url,
  // The browser-based consent flow runs on the public origin.
  trustedOrigins: [appConfig.url],
  // Keep rate limiting active in development and production. This matters
  // because anonymous RFC 7591 registration is intentionally enabled below.
  rateLimit: {
    enabled: true,
    window: 60,
    max: 100,
  },
  // Cloudflare Tunnel overwrites this header at the edge. Do not expose the
  // origin directly, otherwise callers could spoof the IP used for rate limits.
  advanced: {
    ipAddress: {
      ipAddressHeaders: ["cf-connecting-ip"],
    },
  },
  disabledPaths: ["/token"],
  database: drizzleAdapter(db, {
    provider: "sqlite",
    schema: { ...tables, relations },
  }),
  emailAndPassword: {
    enabled: true,
  },
  plugins: [
    jwt({ disableSettingJwtHeader: true }),
    mcp({
      loginPage: "/sign-in.html",
      consentPage: "/consent.html",
      signup: { page: "/sign-up.html" },
      resource: MCP_RESOURCE,
      // Compatibility fallback for MCP clients that require RFC 7591 DCR.
      // CIMD remains enabled below and is still preferred where supported.
      allowDynamicClientRegistration: true,
      allowUnauthenticatedClientRegistration: true,
      clientRegistrationDefaultApplicationType: "infer",
      // Keep the existing OIDC identity and refresh-token capabilities while
      // avoiding any broader scopes for anonymously registered clients.
      clientRegistrationDefaultScopes: [
        "openid",
        "profile",
        "email",
        "offline_access",
      ],
      // OAuth Provider's per-endpoint limit is 5 registrations per IP/minute.
      rateLimit: {
        register: { window: 60, max: 5 },
      },
    }),
    cimd({
      fetchClientMetadataResource,
      metadataProfile: "mcp-2026-07-28",
      // Gemini's user-bound client metadata is hosted on accountlinking.google.com,
      // while its assertion-signing keys are served from www.gstatic.com.
      // Keep this exception scoped to Google's exact client-ID prefix and JWKS URL.
      isCrossOriginJwksUriAllowed: ({ clientId, jwksUri }) =>
        clientId.startsWith(
          "https://accountlinking.google.com/clientidmetadata/user_bound_provider/user_bound_custom-mcp-",
        ) &&
        jwksUri ===
          "https://www.gstatic.com/account-linking/.well-known/client-assertion-signature-verification-key.json",
    }),
  ],
});

export type Auth = typeof auth;
