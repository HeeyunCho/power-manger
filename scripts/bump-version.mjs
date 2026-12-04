#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { execSync } from "node:child_process";

const args = process.argv.slice(2);
const target = args.find((a) => !a.startsWith("-"));
const shouldTag = args.includes("--tag");

if (!target) {
  console.error("Usage: pnpm bump <patch|minor|major|x.y.z> [--tag]");
  process.exit(1);
}

const root = process.cwd();
const pkgPath = path.join(root, "package.json");
const tauriConfPath = path.join(root, "src-tauri", "tauri.conf.json");
const cargoTomlPath = path.join(root, "src-tauri", "Cargo.toml");

const pkg = JSON.parse(fs.readFileSync(pkgPath, "utf8"));
const current = pkg.version;

function computeNextVersion(cur, spec) {
  const match = /^(\d+)\.(\d+)\.(\d+)$/.exec(cur);
  if (!match) {
    throw new Error(`Invalid current version: ${cur}`);
  }
  let [major, minor, patch] = match.slice(1).map(Number);

  if (spec === "patch") return `${major}.${minor}.${patch + 1}`;
  if (spec === "minor") return `${major}.${minor + 1}.0`;
  if (spec === "major") return `${major + 1}.0.0`;
  if (/^\d+\.\d+\.\d+$/.test(spec)) return spec;

  throw new Error(`Invalid bump target "${spec}". Use patch, minor, major, or x.y.z.`);
}

const next = computeNextVersion(current, target);

// 1. Update package.json
pkg.version = next;
fs.writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + "\n", "utf8");

// 2. Update src-tauri/tauri.conf.json
const tauriConf = JSON.parse(fs.readFileSync(tauriConfPath, "utf8"));
tauriConf.version = next;
fs.writeFileSync(tauriConfPath, JSON.stringify(tauriConf, null, 2) + "\n", "utf8");

// 3. Update src-tauri/Cargo.toml (only the [package] version line)
const cargoToml = fs.readFileSync(cargoTomlPath, "utf8");
const updatedCargo = cargoToml.replace(
  /^(\[package\][\s\S]*?^version\s*=\s*")([^"]+)(")/m,
  `$1${next}$3`
);
if (updatedCargo === cargoToml && current !== next) {
  throw new Error("Failed to update version in src-tauri/Cargo.toml");
}
fs.writeFileSync(cargoTomlPath, updatedCargo, "utf8");

console.log(`Bumped version: ${current} -> ${next}`);
console.log("  - package.json");
console.log("  - src-tauri/tauri.conf.json");
console.log("  - src-tauri/Cargo.toml");

if (shouldTag) {
  execSync("git add package.json src-tauri/tauri.conf.json src-tauri/Cargo.toml", {
    stdio: "inherit",
  });
  execSync(`git commit -m "chore(release): v${next}"`, { stdio: "inherit" });
  execSync(`git tag -a v${next} -m "Release v${next}"`, { stdio: "inherit" });
  console.log(`Created commit and annotated tag v${next}. Push with: git push --follow-tags`);
}
