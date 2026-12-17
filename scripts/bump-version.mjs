#!/usr/bin/env node
// Auto-increment the patch version for a release. --dry-run prints
// {"current","next"} without writing anything (used by the test suite).
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const pkgPath = path.join(root, "package.json");
const lockPath = path.join(root, "package-lock.json");

const pkg = JSON.parse(readFileSync(pkgPath, "utf8"));
const match = /^(\d+)\.(\d+)\.(\d+)(?:[-+][0-9A-Za-z.-]+)?$/.exec(pkg.version);
if (!match) throw new Error(`invalid semver in package.json: ${pkg.version}`);
const next = `${match[1]}.${match[2]}.${Number(match[3]) + 1}`;

if (process.argv.includes("--dry-run")) {
  console.log(JSON.stringify({ current: pkg.version, next }));
} else {
  pkg.version = next;
  writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + "\n");
  const lock = JSON.parse(readFileSync(lockPath, "utf8"));
  lock.version = next;
  if (lock.packages?.[""]) lock.packages[""].version = next;
  writeFileSync(lockPath, JSON.stringify(lock, null, 2) + "\n");
  console.log(next);
}
