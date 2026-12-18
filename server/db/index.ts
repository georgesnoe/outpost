import { DatabaseSync } from "node:sqlite";
import { drizzle } from "drizzle-orm/node-sqlite";
import { BOOTSTRAP_SQL, PRAGMAS_SQL } from "~/db/bootstrap";
import { DB_FILE_NAME, ensureConfigDir } from "~/db/paths";
import { relations } from "~/db/schema";

ensureConfigDir();

/** The raw node:sqlite handle, useful for pragma statements and diagnostics. */
export const sqlite = new DatabaseSync(DB_FILE_NAME);
sqlite.exec(PRAGMAS_SQL);

// Create the tables on first run. Safe to repeat on every start.
sqlite.exec(BOOTSTRAP_SQL);

/**
 * Prune abandoned anonymous DCR registrations after 30 days. A client is
 * considered unused only when it has never received an access/refresh token
 * and has never obtained consent. CIMD clients (client_discovery_id != NULL)
 * and user-owned clients are deliberately excluded.
 *
 * Better Auth does not expose a last-used timestamp for OAuth clients, so this
 * conservative policy never deletes a client that has completed authorization.
 */
const pruneAbandonedDynamicClients = () => {
  const cutoff = Date.now() - 30 * 24 * 60 * 60 * 1000;
  const result = sqlite
    .prepare(
      `
      DELETE FROM oauth_client
      WHERE user_id IS NULL
        AND client_discovery_id IS NULL
        AND created_at IS NOT NULL
        AND created_at < ?
        AND NOT EXISTS (
          SELECT 1 FROM oauth_access_token token
          WHERE token.client_id = oauth_client.client_id
        )
        AND NOT EXISTS (
          SELECT 1 FROM oauth_refresh_token token
          WHERE token.client_id = oauth_client.client_id
        )
        AND NOT EXISTS (
          SELECT 1 FROM oauth_consent consent
          WHERE consent.client_id = oauth_client.client_id
        )
    `,
    )
    .run(cutoff);

  if (result.changes > 0) {
    console.info(
      `[auth] pruned ${result.changes} abandoned anonymous OAuth client registration(s).`,
    );
  }
};

pruneAbandonedDynamicClients();
const clientCleanupTimer = setInterval(
  pruneAbandonedDynamicClients,
  24 * 60 * 60 * 1000,
);
clientCleanupTimer.unref?.();

/** Drizzle client bound to the SQLite file under ~/.config/outpost. */
export const db = drizzle({ client: sqlite, relations });

export { DB_FILE_NAME, OUTPOST_CONFIG_DIR } from "~/db/paths";
