#!/usr/bin/env node
// Build + stamp a versioned release directory:
//   releases/v<version>/LLM Switcher.app
//   releases/v<version>/LLM Switcher_<version>_<arch>.dmg
//   releases/v<version>/manifest.json  (hashes, date, version)
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

// Every release gets a fresh patch version and therefore its own directory.
const bumped = spawnSync("node", ["scripts/bump-version.mjs"], {
  cwd: root,
  encoding: "utf8",
});
if (bumped.status !== 0) throw new Error(`version bump failed: ${bumped.stderr}`);
const version = bumped.stdout.trim();
console.log(`Release version: ${version}`);

const synced = spawnSync("npm", ["run", "sync-version"], { cwd: root, stdio: "inherit" });
if (synced.status !== 0) throw new Error("version sync failed");

const bundle = path.join(root, "src-tauri/target/release/bundle");
const out = path.join(root, "releases", `v${version}`);

const built = spawnSync("npm", ["run", "tauri", "build"], {
  cwd: root,
  stdio: "inherit",
  shell: process.platform === "win32",
});
if (built.status !== 0) throw new Error(`tauri build failed (${built.status})`);

mkdirSync(out, { recursive: true });
const macos = path.join(bundle, "macos");
const dmgDir = path.join(bundle, "dmg");
const artifacts = [];

for (const name of readdirSync(macos).filter((n) => n.endsWith(".app"))) {
  const dest = path.join(out, name);
  cpSync(path.join(macos, name), dest, { recursive: true, force: true });
  artifacts.push(dest);
}
for (const name of readdirSync(dmgDir).filter((n) => n.endsWith(".dmg"))) {
  const dest = path.join(out, name);
  cpSync(path.join(dmgDir, name), dest, { force: true });
  artifacts.push(dest);
}
if (!artifacts.length) throw new Error("no bundles produced");

// A .app is a directory: hash its files in sorted order, including relative paths.
function digestArtifact(file) {
  const hash = createHash("sha256");
  let bytes = 0;
  function visit(p) {
    const st = statSync(p);
    if (st.isDirectory()) {
      for (const name of readdirSync(p).sort()) visit(path.join(p, name));
    } else {
      const data = readFileSync(p);
      hash.update(path.relative(file, p));
      hash.update(data);
      bytes += data.length;
    }
  }
  visit(file);
  return { sha256: hash.digest("hex"), bytes };
}

const manifest = {
  product: "LLM Switcher",
  version,
  built_at: new Date().toISOString(),
  artifacts: artifacts.map((p) => ({
    name: path.basename(p),
    ...digestArtifact(p),
  })),
};
writeFileSync(path.join(out, "manifest.json"), JSON.stringify(manifest, null, 2) + "\n");
console.log(`\nVersioned release: ${path.relative(root, out)}/ (v${version})`);

// Only the live release stays at the top level of releases/. Everything older
// is moved into releases/archive/ so it is kept but out of the way.
const releasesRoot = path.join(root, "releases");
const archiveRoot = path.join(releasesRoot, "archive");
mkdirSync(archiveRoot, { recursive: true });
for (const name of readdirSync(releasesRoot)) {
  if (!/^v\d+\.\d+\.\d+$/.test(name) || name === `v${version}`) continue;
  const src = path.join(releasesRoot, name);
  if (!statSync(src).isDirectory()) continue;
  const dest = path.join(archiveRoot, name);
  if (existsSync(dest)) rmSync(dest, { recursive: true, force: true });
  renameSync(src, dest);
  console.log(`Archived ${name} -> releases/archive/${name}`);
}
