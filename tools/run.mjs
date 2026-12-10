import { spawnSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const app = path.join(root, "app");
const tmp = path.join(root, "tmp");
mkdirSync(tmp, { recursive: true });
const env = { ...process.env, TMPDIR: tmp, TMP: tmp, TEMP: tmp };
function run(command, args, cwd = root) {
  const result = spawnSync(command, args, {
    cwd,
    env,
    stdio: "inherit",
  });
  if (result.error) {
    console.error(result.error.message);
    process.exit(1);
  }
  if (result.status !== 0) process.exit(result.status ?? 1);
}
function wasm() {
  run("cargo", [
    "build",
    "--locked",
    "--release",
    "-p",
    "eigenvista-wasm",
    "--target",
    "wasm32-unknown-unknown",
  ]);
  run("wasm-bindgen", [
    "target/wasm32-unknown-unknown/release/eigenvista_wasm.wasm",
    "--target",
    "web",
    "--out-dir",
    "app/src/wasm",
  ]);
}
function runFrontendTool(entry, args) {
  run(process.execPath, [path.join(app, "node_modules", entry), ...args], app);
}
switch (process.argv[2]) {
  case "wasm":
    wasm();
    break;
  case "dev":
    wasm();
    runFrontendTool("vite/bin/vite.js", ["--host", "127.0.0.1"]);
    break;
  case "build":
    wasm();
    runFrontendTool("typescript/bin/tsc", ["--noEmit"]);
    runFrontendTool("vite/bin/vite.js", ["build"]);
    break;
  case "test":
    run("cargo", ["test", "--locked"]);
    break;
  case "e2e":
    run("cargo", [
      "run",
      "--locked",
      "-p",
      "eigenvista-format",
      "--example",
      "reference_documents",
    ]);
    runFrontendTool("@playwright/test/cli.js", ["test"]);
    break;
  case "desktop":
    runFrontendTool("@tauri-apps/cli/tauri.js", ["dev"]);
    break;
  case "desktop-build":
    runFrontendTool("@tauri-apps/cli/tauri.js", [
      "build",
      "--debug",
      ...(process.platform === "darwin"
        ? ["--bundles", "app"]
        : ["--no-bundle"]),
    ]);
    break;
  default:
    throw new Error(
      "Expected wasm, dev, build, test, e2e, desktop, or desktop-build",
    );
}
