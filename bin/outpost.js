#!/usr/bin/env node
import { createRequire } from "node:module";
import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";

const require = createRequire(import.meta.url);
const platform = process.platform;
const arch = process.arch;
const isMusl = platform === "linux"
  && !process.report?.getReport?.().header?.glibcVersionRuntime;

const os = platform === "win32" ? "win32"
  : platform === "darwin" ? "darwin"
  : platform === "linux" ? "linux"
  : null;

if (!os) {
  console.error(`Outpost does not provide a package for platform "${platform}".`);
  process.exit(1);
}

if (os === "linux" && arch === "arm" && isMusl) {
  console.error("32-bit ARM musl systems are not supported; the Node.js ARMv7 fallback targets glibc.");
  process.exit(1);
}

const variant = os === "linux" && arch !== "arm" && isMusl ? "-musl" : "";
const packageName = `@georgesnoe/outpost-${os}-${arch}${variant}`;

let packageRoot;
try {
  packageRoot = dirname(require.resolve(`${packageName}/package.json`));
} catch {
  console.error([
    `No Outpost distribution is installed for ${os}/${arch}${variant}.`,
    `Expected optional package: ${packageName}`,
    "Supported targets are listed at https://github.com/georgesnoe/outpost#platform-support.",
  ].join("\n"));
  process.exit(1);
}

let command;
let args;
if (os === "linux" && arch === "arm") {
  // Bun does not currently ship a 32-bit ARM compiler/runtime. armv7 uses
  // Nitro's bundled Node server output and therefore requires Node.js 22.13+.
  command = process.execPath;
  args = [join(packageRoot, "server", "index.mjs"), ...process.argv.slice(2)];
} else {
  command = join(packageRoot, "bin", os === "win32" ? "outpost.exe" : "outpost");
  args = process.argv.slice(2);
}

const result = spawnSync(command, args, { stdio: "inherit" });
if (result.error) {
  console.error(`Failed to launch Outpost: ${result.error.message}`);
  process.exit(1);
}
process.exit(result.status ?? 1);
