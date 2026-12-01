#!/usr/bin/env node
// Single source of truth for the engine / wheel version.
//
// `VERSION` is authoritative. This script either syncs every manifest to it
// (default) or verifies they already match (`--check`), which CI runs.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const check = process.argv.includes("--check");
const versionFile = path.join(root, "VERSION");
const version = fs.readFileSync(versionFile, "utf8").trim();

if (!/^\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?$/.test(version)) {
  console.error(`VERSION must contain a semver string, got '${version}'`);
  process.exit(1);
}

const targets = [
  { file: "core/Cargo.toml", section: "package" },
  { file: "sets/Cargo.toml", section: "package" },
  { file: "py/Cargo.toml", section: "package" },
  { file: "py/pyproject.toml", section: "project" },
];

function readVersion(text, section) {
  const lines = text.split("\n");
  let inSection = false;
  for (const line of lines) {
    const trimmed = line.trim();
    if (trimmed.startsWith("[") && trimmed.endsWith("]")) {
      inSection = trimmed === `[${section}]`;
      continue;
    }
    if (inSection && /^version\s*=/.test(trimmed)) {
      const match = trimmed.match(/^version\s*=\s*"([^"]*)"/);
      return match ? match[1] : null;
    }
  }
  return null;
}

function writeVersion(text, section, next) {
  const lines = text.split("\n");
  let inSection = false;
  let changed = false;
  for (let i = 0; i < lines.length; i += 1) {
    const trimmed = lines[i].trim();
    if (trimmed.startsWith("[") && trimmed.endsWith("]")) {
      inSection = trimmed === `[${section}]`;
      continue;
    }
    if (inSection && /^version\s*=/.test(trimmed)) {
      lines[i] = `version = "${next}"`;
      changed = true;
      break;
    }
  }
  if (!changed) {
    throw new Error(`no version field in [${section}]`);
  }
  return lines.join("\n");
}

let failures = 0;
for (const target of targets) {
  const file = path.join(root, target.file);
  const text = fs.readFileSync(file, "utf8");
  const current = readVersion(text, target.section);
  if (current === version) {
    if (!check) console.log(`unchanged ${target.file} (${version})`);
    continue;
  }
  if (check) {
    console.error(
      `version mismatch: ${target.file} has '${current}', VERSION has '${version}'`
    );
    failures += 1;
    continue;
  }
  fs.writeFileSync(file, writeVersion(text, target.section, version));
  console.log(`updated ${target.file}: ${current} -> ${version}`);
}

if (failures > 0) {
  console.error(
    "Run `node tools/release/version.mjs` to sync the manifests, then re-run the check."
  );
  process.exit(1);
}
if (check) console.log(`version ${version} is consistent across manifests`);
