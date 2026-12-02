import "dotenv/config";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import {
  appConfigSchema,
  DEFAULT_APP_CONFIG,
  ENV_OVERRIDES,
  type AppConfig,
} from "./schema";

/** Directory that holds the database and the config file. */
export const OUTPOST_CONFIG_DIR = join(homedir(), ".config", "outpost");

/** Path of the user-editable config file. */
export const CONFIG_PATH = join(OUTPOST_CONFIG_DIR, "config.json");

const HELP_TEXT = `Outpost - standalone MCP server

Usage: outpost [options]

Options:
  -h, --help       Show this help message and exit
  --port <number>  Set the HTTP server port (1-65535; default: 65432)
  --no-logs        Disable audit logging (overrides config and environment)
  --logs-in-cwd    Store outpost.log in the current working directory

Logging configuration:
  config.json      Set "enableLogs": false to disable audit logging
  OUTPOST_ENABLE_LOGS=0  Disable audit logging through the environment

By default, logs are written to the Outpost config directory:
  ${OUTPOST_CONFIG_DIR}
`;

if (process.argv.includes("--help") || process.argv.includes("-h")) {
  console.log(HELP_TEXT);
  process.exit(0);
}

/**
 * Reads and validates the explicit command-line port, if supplied.
 * Supports both --port 8080 and --port=8080.
 */
function getCliPort(): number | undefined {
  const args = process.argv.slice(2);
  let port: number | undefined;
  for (let i = 0; i < args.length; i += 1) {
    const arg = args[i];
    if (arg === undefined) continue;
    let value: string | undefined;
    if (arg === "--port") {
      value = args[i + 1];
      if (!value || value.startsWith("--")) {
        console.error("[cli] --port requires a value between 1 and 65535.");
        process.exit(1);
      }
      i += 1;
    } else if (arg.startsWith("--port=")) {
      value = arg.slice("--port=".length);
    } else continue;
    if (!value || !/^\d+$/.test(value)) {
      console.error("[cli] invalid port. Use an integer between 1 and 65535.");
      process.exit(1);
    }
    const parsed = Number(value);
    if (!Number.isSafeInteger(parsed) || parsed < 1 || parsed > 65535) {
      console.error("[cli] invalid port. Use an integer between 1 and 65535.");
      process.exit(1);
    }
    port = parsed;
  }
  return port;
}
const CLI_PORT = getCliPort();
/**
 * Ensures the config directory and file exist. A missing file is created as
 * `{}` (all defaults) — environment variables are deliberately not written
 * into it.
 */
export function ensureConfigFile(): string {
  mkdirSync(OUTPOST_CONFIG_DIR, { recursive: true });
  if (!existsSync(CONFIG_PATH)) {
    writeFileSync(CONFIG_PATH, `${JSON.stringify({}, null, 2)}\n`, "utf8");
  }
  return CONFIG_PATH;
}

/** Reads config.json, applies defaults and then environment overrides. */
export function loadAppConfig(): AppConfig {
  ensureConfigFile();

  let raw: unknown = {};
  try {
    const text = readFileSync(CONFIG_PATH, "utf8").trim();
    if (text) raw = JSON.parse(text);
  } catch (error) {
    console.warn(
      `[config] could not parse ${CONFIG_PATH}: ${(error as Error).message}`,
    );
  }

  const parsed = appConfigSchema.parse(raw ?? {});

  const overrides: Partial<AppConfig> = {};
  const port = Number(process.env[ENV_OVERRIDES.port]);
  if (Number.isInteger(port) && port > 0 && port <= 65535)
    overrides.port = port;

  const secret = process.env[ENV_OVERRIDES.secret];
  if (secret) overrides.secret = secret;

  const url = process.env[ENV_OVERRIDES.url];
  if (url) overrides.url = url;

  const dbFileName = process.env[ENV_OVERRIDES.dbFileName];
  if (dbFileName) overrides.dbFileName = dbFileName;

  const mcpResourceUrl = process.env[ENV_OVERRIDES.mcpResourceUrl];
  if (mcpResourceUrl) overrides.mcpResourceUrl = mcpResourceUrl;

  const enableLogs = process.env[ENV_OVERRIDES.enableLogs];
  if (enableLogs === "0") overrides.enableLogs = false;
  else if (enableLogs === "1") overrides.enableLogs = true;

  // Explicit command-line switches take precedence over environment/config.
  if (process.argv.includes("--no-logs")) overrides.enableLogs = false;
  if (CLI_PORT !== undefined) overrides.port = CLI_PORT;

  return appConfigSchema.parse({ ...parsed, ...overrides });
}

/** Resolved configuration for the current process. */
export const appConfig = loadAppConfig();

/** Reloads the config file (useful after editing it at runtime). */
export function reloadAppConfig(): AppConfig {
  const reloaded = loadAppConfig();
  Object.assign(appConfig, reloaded);
  return appConfig;
}

export { appConfigSchema, DEFAULT_APP_CONFIG, type AppConfig };
