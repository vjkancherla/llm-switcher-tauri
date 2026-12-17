#!/usr/bin/env node
// Single source of truth: package.json "version".
// Called by prebuild/pretauri so no build can ship an unsynced version.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const pkgPath = path.join(root, "package.json");
const tauriPath = path.join(root, "src-tauri/tauri.conf.json");
const cargoPath = path.join(root, "src-tauri/Cargo.toml");

const version = JSON.parse(readFileSync(pkgPath, "utf8")).version;
if (!/^\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?$/.test(version)) {
  throw new Error(`invalid semver in package.json: ${version}`);
}

function syncField(file, find, replacement, label) {
  const text = readFileSync(file, "utf8");
  const match = text.match(find.pattern);
  if (!match) throw new Error(`could not find version in ${label}`);
  if (match[1] !== version) {
    writeFileSync(file, text.replace(find.pattern, replacement));
  }
  console.log(`${label} -> ${version}`);
}

syncField(
  tauriPath,
  { pattern: /"version":\s*"([^"]+)"/ },
  `"version": "${version}"`,
  "src-tauri/tauri.conf.json",
);
syncField(
  cargoPath,
  { pattern: /^version = "([^"]+)"/m },
  `version = "${version}"`,
  "src-tauri/Cargo.toml",
);
