// Build a local, unsigned Windows installer from the repository's locked inputs.
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { stageWindowsAiConnector } from "./package-ai-connector.mjs";
import {
  ABOUT_VERSION, assertEqualManifest, digest, licenseSupplements, npmNotices,
  packageSourceFiles, rustNotices, snapshotFiles, testerEnvironment, treeManifest,
} from "./package-support.mjs";

if (process.platform !== "win32" || process.arch !== "x64")
  throw Error("The Windows installer requires native x64 Node on Windows.");

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const app = path.join(root, "app");
const tauri = path.join(app, "node_modules", "@tauri-apps", "cli", "tauri.js");
const target = "x86_64-pc-windows-msvc";
const targetRelease = path.join(root, "target", target, "release");
const environment = testerEnvironment(process.env, root);
const tmp = environment.TMPDIR;
fs.mkdirSync(tmp, { recursive: true });
const stage = fs.mkdtempSync(path.join(tmp, "package-windows-"));
const payload = path.join(stage, "payload");
fs.mkdirSync(payload);
const config = JSON.parse(fs.readFileSync(path.join(app, "src-tauri", "tauri.conf.json"), "utf8"));
assert.equal(config.productName, "EigenVista");
assert.equal(config.identifier, "org.uvar-apps.eigenvista");
assert.match(config.version, /^\d+\.\d+\.\d+$/);
const run = (command, args, cwd = root, capture = false) =>
  execFileSync(command, args, {
    cwd, env: environment, encoding: "utf8",
    stdio: capture ? ["ignore", "pipe", "inherit"] : "inherit",
  })?.trim();
const node = (script, args, cwd) => run(process.execPath, [script, ...args], cwd);
const outputJson = (file, value) =>
  fs.writeFileSync(file, JSON.stringify(value, null, 2) + "\n", { flag: "wx" });

if (!fs.existsSync(tauri)) throw Error("Run npm --prefix app ci before packaging.");
assert.equal(run("cargo", ["about", "--version"], root, true), "cargo-about " + ABOUT_VERSION);
const revision = run("git", ["rev-parse", "HEAD"], root, true);
const status = () => run("git", ["status", "--porcelain=v1"], root, true);
const sourceStatus = status();
const sourceManifest = () => snapshotFiles(root, packageSourceFiles(root,
  run("git", ["ls-files", "--cached", "--others", "--exclude-standard", "-z", "--",
    "app", "crates", "docs", "fixtures", "packaging", "palettes", "shaders", "skills",
    "tools", "vendor", "Cargo.toml", "Cargo.lock", "CITATION.cff", "LICENSE",
    "rust-toolchain.toml"], root, true).split("\0").filter(Boolean)));
const initialSource = sourceManifest();
const started = new Date().toISOString().replace(/[-:]/g, "").replace(/\.\d+Z$/, "Z");
const name = "EigenVista-" + config.version + "-windows-x64-" + started + "-" + revision.slice(0, 7) + (sourceStatus ? "-dirty" : "");
const dist = path.join(root, "artifacts", "distributions", name);

run("cargo", ["build", "--locked", "--target", target, "--release", "-p", "eigenvista-control", "-p", "eigenvista-convert"]);
node(tauri, ["build", "--ci", "--target", target, "--no-bundle", "--", "--locked"], app);
const copy = (source, dest) => {
  const file = path.join(payload, dest);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.copyFileSync(path.resolve(root, source), file, fs.constants.COPYFILE_EXCL);
};
for (const [source, dest] of [
  ["LICENSE", "LICENSE.txt"], ["CITATION.cff", "CITATION.cff"],
  ["docs/user-guide.md", "User-guide.md"],
  ["docs/structure-imports.md", "Structure-imports.md"],
  ["docs/cube-import.md", "Cube-import.md"], ["docs/molden-import.md", "Molden-import.md"],
  ["docs/windows.md", "Windows.md"],
  ["packaging/examples/water.pdb", "Examples/water.pdb"],
  ["packaging/examples/water.xyz", "Examples/water.xyz"],
  ["fixtures/molden/water-rhf-ccpvdz.molden", "Examples/water.molden"],
  ["fixtures/cube/signed-affine.cube", "Examples/signed-affine.cube"],
  ["tools/site/examples/salicylic-acid-rhf.molden", "Examples/salicylic-acid-rhf.molden"],
  ["tools/site/examples/bicyclic-c7h10.molden", "Examples/bicyclic-c7h10.molden"],
  ["tools/site/examples/README.md", "Examples/README.md"],
  ["shaders/README.md", "Notices/Classic-shaders.md"],
  [path.join(targetRelease, "eigenvista-convert.exe"), "eigenvista-convert.exe"],
]) copy(source, dest);
for (const source of ["README.md", "IODATA-LICENSE.txt"])
  copy("fixtures/molden/third-party/" + source, "Notices/Molden-test-data/" + source);
for (const source of ["LICENSE-MIT", "ORIGIN.md", "UPSTREAM-SHA256.json", "UPSTREAM-PATCHES.json"])
  copy("vendor/sesmesh/" + source, "Notices/Sesmesh/" + source);
for (const [source, folder] of [["palettes", "Palettes"], ["app/shaders", "Shaders"]])
  for (const entry of fs.readdirSync(path.join(root, source), { withFileTypes: true }))
    if (entry.isFile()) copy(source + "/" + entry.name, folder + "/" + entry.name);

const helper = path.join(targetRelease, "eigenvista-ctl.exe");
stageWindowsAiConnector({ repositoryRoot: root, payload, client: helper });
assert.equal(run(helper, ["--version"], root, true), "eigenvista-ctl " + config.version);
assert.match(run(helper, ["launch", "--help"], root, true), /--workspace ABSOLUTE_DIR/);

const about = path.join(stage, "about-windows.toml");
const report = path.join(stage, "rust-licenses.json");
fs.writeFileSync(about, fs.readFileSync(path.join(root, "packaging", "about.toml"), "utf8")
  .replace("aarch64-apple-darwin", target));
run("cargo", ["about", "generate", "--locked", "--workspace", "--fail", "--format", "json", "--config", about, "--output-file", report]);
rustNotices(JSON.parse(fs.readFileSync(report, "utf8")), path.join(payload, "Notices", "Rust.txt"), [
  ...licenseSupplements(path.join(root, "packaging", "licenses")),
  ...licenseSupplements(path.join(root, "packaging", "licenses", "windows")),
]);
npmNotices(app, path.join(payload, "Notices", "Frontend.txt"));
node(path.join(root, "tools", "verify-package-examples.mjs"), [
  path.join(app, "src", "wasm"), path.join(payload, "Examples"),
  path.join(payload, "eigenvista-convert.exe"), path.join(stage, "example.eigenvista"),
]);

const executables = ["eigenvista-desktop.exe", "eigenvista-convert.exe", "eigenvista-ctl.exe"];
const releaseFiles = Object.fromEntries(executables.map((file) => {
  const bytes = fs.readFileSync(path.join(targetRelease, file));
  assert(bytes.length >= 64 && bytes.readUInt16LE(0) === 0x5a4d, "Expected PE executable: " + file);
  const pe = bytes.readUInt32LE(0x3c);
  assert(pe <= bytes.length - 6 && bytes.readUInt32LE(pe) === 0x4550 && bytes.readUInt16LE(pe + 4) === 0x8664,
    "Expected Windows x64 executable: " + file);
  return [file, { bytes: bytes.length, sha256: digest(bytes) }];
}));
const buildInfo = {
  version: config.version, gitRevision: revision, sourceDirty: Boolean(sourceStatus),
  sourceStatus, sourceManifestSha256: digest(JSON.stringify(initialSource)), target, host: os.version(), signing: "unsigned",
  toolchain: { rust: run("rustc", ["--version"], root, true), node: process.version, wasmBindgen: run("wasm-bindgen", ["--version"], root, true) },
  releaseFiles, resources: treeManifest(payload), embeddedAssets: treeManifest(path.join(app, "dist")),
};
outputJson(path.join(payload, "BUILD-INFO.json"), buildInfo);
const staged = treeManifest(payload);
const resources = Object.fromEntries(Object.keys(staged).map((file) => [
  path.join(payload, ...file.split("/")).replaceAll("\\", "/"), file,
]));
const configPath = path.join(stage, "tauri-nsis.json");
outputJson(configPath, { bundle: {
  targets: ["nsis"], copyright: "Copyright (c) 2026 - Ugo Varetto",
  publisher: "Ugo Varetto", homepage: "https://uvar-apps.github.io/eigenvista/",
  licenseFile: "../../LICENSE", resources, windows: { nsis: { installMode: "currentUser" } },
}});
node(tauri, ["bundle", "--ci", "--no-sign", "--no-binary-patching", "--target", target, "--bundles", "nsis", "--config", configPath], app);
assertEqualManifest(staged, treeManifest(payload));
assertEqualManifest(initialSource, sourceManifest());
assert.equal(status(), sourceStatus, "Source status changed while building the installer");

fs.mkdirSync(path.dirname(dist), { recursive: true });
fs.mkdirSync(dist);
const installer = "EigenVista_" + config.version + "_x64-setup.exe";
const installed = path.join(dist, installer);
fs.copyFileSync(path.join(targetRelease, "bundle", "nsis", installer), installed, fs.constants.COPYFILE_EXCL);
fs.writeFileSync(installed + ".sha256", digest(fs.readFileSync(installed)) + "  " + installer + "\n", { flag: "wx" });
fs.copyFileSync(path.join(payload, "BUILD-INFO.json"), path.join(dist, "BUILD-INFO.json"), fs.constants.COPYFILE_EXCL);
console.log("WINDOWS_PACKAGE_PASS " + installed);
