# Outpost

A single-host [Nitro](https://nitro.build) v3 server that exposes a set of
system/file/process/search tools over MCP, with [Better Auth](https://www.better-auth.com)
providing authentication and an OAuth 2.1 authorization server for MCP clients.

## Stack

- **Nitro v3 / H3 v2** server (`server/`)
- **`@modelcontextprotocol/server`** for the MCP endpoint at `/mcp`
- **Better Auth** with the `jwt`, `mcp` and `cimd` plugins
- **Drizzle ORM** using Node's built-in `node:sqlite` driver (no `sqlite3` package)
- **Bun** for the single-file binary build

## Requirements

- Bun 1.4+ (for `bun install`, `bun run`, and `npm run build:binary`)
- The compiled binary needs no Node.js or Bun installation on the target machine

## Getting started

```bash
bun install
bun run dev
```

On first launch the server creates `~/.config/outpost/config.json` (next to
`outpost.db`) with default values. An empty `{}` means "use defaults". There is
no need to create a `.env` file. The dev server listens on **port 65432** by
default.

## Scripts

| Script                 | Description                                             |
| ---------------------- | ------------------------------------------------------- |
| `bun run dev`          | Start the Nitro development server                      |
| `bun run build`        | Build a regular `.output/` server (Node preset)         |
| `bun run preview`      | Preview a built server                                  |
| `bun run build:binary` | Build a standalone single-file executable into `dist/`  |
| `bun run db:generate`  | Generate a Drizzle migration from `server/db/schema.ts` |
| `bun run db:migrate`   | Apply generated migrations to the SQLite database       |
| `bun run db:push`      | Push the schema directly to the database                |
| `bun run db:studio`    | Open Drizzle Studio                                     |
| `bun run format`       | Format the project with Prettier                        |
| `bun run lint`         | Lint with ESLint                                        |

## Install from npm

Outpost is distributed through npm as a platform-specific standalone executable.
Install it globally with either package manager:

```bash
npm install --global @georgesnoe/outpost
# or
bun add --global @georgesnoe/outpost
```

Then start it from any directory with `outpost`. npm/Bun selects the matching
OS, CPU and (on Linux) libc package. The standalone executable does not need a
language runtime. The small npm launcher needs Node.js 20+; the ARMv7 fallback
needs Node.js 22.13+ to run the bundled Nitro server.

## Platform support

| OS | CPU | Runtime / libc |
| --- | --- | --- |
| Linux | x64 | Standalone, glibc |
| Linux | arm64 (AArch64) | Standalone, glibc |
| Linux | armv7 (32-bit ARM) | Node.js 22.13+ fallback, glibc |
| Linux | x64 | Standalone, musl (Alpine) |
| Linux | arm64 (AArch64) | Standalone, musl |
| macOS | x64 (Intel) | Standalone |
| macOS | arm64 (Apple Silicon) | Standalone |
| Windows | x64 | Standalone |
| Windows | arm64 (Windows on ARM) | Standalone |

ARMv6, 32-bit ARM musl, and architectures not listed above are not currently
supported by Bun's compiler or the Node.js ARMv7 fallback. These are upstream
runtime/toolchain limitations; the workflow does not publish binaries that
would be incompatible with those machines.

## Release automation

GitHub Actions runs a build check on pushes to `main` and pull requests. To
publish a release, create an npm granular access token with publish permission,
add it to the GitHub repository secrets as `NPM_TOKEN`, then push a semantic
version tag such as `v0.1.0`. The `publish.yml` workflow builds eight
standalone binaries plus the ARMv7 Node.js fallback, publishes all nine
platform packages, and finally publishes the main package. Versions are taken
from the tag.

The npm scope in this repository is `@georgesnoe`; the npm account or
organization controlling that scope must own these package names. If your npm
scope differs, update the names in `package.json`, `bin/outpost.js`, and
`.github/workflows/publish.yml` before the first release.

## Build a binary locally

```bash
bun run build:binary
```

Set `BINARY_TARGET` to cross-compile one of the standalone targets above, for
example `BINARY_TARGET=bun-linux-arm64 bun run build:binary`. The output is
written to `dist/outpost` (`.exe` on Windows).

## Configuration

Runtime configuration lives in `~/.config/outpost/config.json`, next to the
SQLite database. It is created automatically as `{}` on first launch; see
`config.example.json` and `config.schema.json` in the repository for the
schema and a template.

| Key              | Default                       | Purpose                                               |
| ---------------- | ----------------------------- | ----------------------------------------------------- |
| `port`           | `65432`                       | Port the server listens on                            |
| `secret`         | development fallback          | Session/token signing secret — set this in production |
| `url`            | `http://localhost:65432`      | Public origin used by Better Auth (the tunnel URL)    |
| `dbFileName`     | `outpost.db`                  | SQLite filename, resolved inside `~/.config/outpost`  |
| `mcpResourceUrl` | `https://api.example.com/mcp` | Canonical MCP protected resource identifier           |
| `enableLogs`     | `true`                        | Enable/disable audit logging                           |
| `keys`           | `{}`                          | Optional application keys/tokens                      |

Environment variables can override individual keys at runtime:
`PORT`, `BETTER_AUTH_SECRET`, `BETTER_AUTH_URL`, `DB_FILE_NAME`,
`MCP_RESOURCE_URL`, and `OUTPOST_ENABLE_LOGS` (`0` disables audit logs, `1` enables them).
A `.env` file is optional and only acts as an override —
it is never used to create `config.json`.

### Command-line options

```bash
outpost --help
outpost --port 8080
outpost --port=8080
outpost --no-logs
outpost --logs-in-cwd
```

`--port <number>` changes the HTTP listening port for this run (valid range: `1`-`65535`).
It accepts both `outpost --port 8080` and `outpost --port=8080`; the default is `65432`.
The command-line value takes precedence over `PORT` and the `port` config key.
`--no-logs` disables audit logging and takes precedence over both `enableLogs` and
`OUTPOST_ENABLE_LOGS`. `--logs-in-cwd` stores `outpost.log` in the process current
working directory instead of the config directory. By default, logs are stored
in `~/.config/outpost/outpost.log`, alongside `config.json` and the database.
These command-line options can be combined.

The database and Better Auth tables are created automatically on first start,
including from the compiled binary.

## HTTP endpoints

- `/mcp` — OAuth-protected MCP endpoint (stateless `POST`, MCP 2026-07-28)
- `/api/auth/*` — Better Auth routes (sign-in, OAuth 2.1, JWKS, etc.)
- `/sign-in.html` — login page used by the OAuth authorization flow
- `/sign-up.html` — account creation page (`prompt=create`); continues the
  authorization flow automatically after registration
- `/consent.html` — consent page for client authorization
- `/.well-known/oauth-protected-resource` — RFC 9728 metadata for MCP clients

## MCP tools

`exec` plus tools for processes (`process_start`, `process_kill`,
`process_input`, `process_output`, `process_list`, `process_info`), files
(`file_read`, `file_write`, `file_edit`, `file_move`, `file_delete`, …),
directories, searches, system/resources/information, configuration, usage
statistics, clipboard, notifications, port listing and diffs. All tools adapt
their implementation to Windows, macOS and Linux.

Desktop automation tools: `mouse_click`, `mouse_move`, `mouse_scroll`,
`mouse_drag`, `keyboard_type`, `keyboard_press`, `keyboard_hotkey`, `screenshot`,
`get_screen_info`, `get_active_window`, `get_cursor_position`. Browser tools
(`browser_navigate`, `browser_get_info`, `browser_get_tabs`, `browser_back`,
`browser_forward`) drive the **system default browser** through OS-native
APIs. The redundant `browser_switch_tab`, `browser_click`, `browser_type`,
`browser_press`, `browser_drag` and `browser_screenshot` registrations are
commented out in `server/tools/browser.ts` because global mouse/keyboard and
screenshot tools cover them. The `screenshot` tool returns a real MCP
`ImageContent` block, so the agent can see the image.

> **Warning:** these tools are powerful and are not sandboxed. Do not expose
> this server to untrusted networks without authentication and access controls.

## Database schema

`server/db/schema.ts` is generated with:

```bash
bun x auth generate --config ./server/utils/auth.ts --yes
```

The generated relation definitions are kept in Drizzle's Relations v2 form
(`defineRelations`) because the CLI emits the removed v1 API. The generated
tables cover the core auth tables plus the OAuth provider/JWT tables used by
the `mcp` plugin.

## Notes

- `BETTER_AUTH_URL` must be the public origin (the cloudflared tunnel URL), not
  `localhost`. Otherwise the discovery documents advertise a localhost issuer
  and MCP clients report that they cannot find the OAuth parameters.
- `MCP_RESOURCE_URL` must match the public `/mcp` URL exactly, including the
  path, so the `aud` claim and `resource_metadata` challenge point to the same
  resource.
- The `/mcp` route is wrapped with `requireMcpAuth` from `@better-auth/mcp`.
  Unauthenticated requests receive a JSON-RPC 401 with a `WWW-Authenticate`
  header that points at `/.well-known/oauth-protected-resource/mcp`.
- Sessions and OAuth state are stored in the same SQLite file under
  `~/.config/outpost`.
