import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { appConfig, OUTPOST_CONFIG_DIR } from "~/config";

/** Audit logs are stored beside config.json and the database by default. */
const LOG_FILE = process.env.OUTPOST_LOG === "off"
  ? null
  : process.env.OUTPOST_LOG
    ?? (process.argv.includes("--logs-in-cwd")
      ? join(process.cwd(), "outpost.log")
      : join(OUTPOST_CONFIG_DIR, "outpost.log"));

export type AuditEvent = {
  event: string;
  actor: string;
  ip: string | null;
  [key: string]: unknown;
};

export type AuditEntry = AuditEvent & { ts: string };

function format(entry: AuditEntry): string {
  const { ts, event, actor, ip, ...rest } = entry;
  const parts = [`[${ts}]`, event, `actor=${actor}`];
  if (ip) parts.push(`ip=${ip}`);
  for (const [key, value] of Object.entries(rest)) {
    if (value === undefined || value === null) continue;
    parts.push(`${key}=${value}`);
  }
  return parts.join(" ");
}

/** Records one audited action unless logging has been disabled. */
export function audit(event: AuditEvent) {
  if (!appConfig.enableLogs) return;

  const entry: AuditEntry = { ts: new Date().toISOString(), ...event };

  if (LOG_FILE) {
    try {
      appendFileSync(LOG_FILE, `${JSON.stringify(entry)}\n`);
    } catch (error) {
      console.error(
        `outpost: cannot write ${LOG_FILE}: ${(error as Error).message}`,
      );
    }
  }

  console.log(format(entry));
}
