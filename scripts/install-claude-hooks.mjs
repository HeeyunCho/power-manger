#!/usr/bin/env node
/**
 * Safely installs or removes Power Manager lifecycle hooks in ~/.claude/settings.json.
 * Preserves all existing hooks and settings.
 *
 * Usage:
 *   pnpm hooks:claude
 *   pnpm hooks:claude --uninstall
 */
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const uninstall = process.argv.includes("--uninstall");
const settingsPath = path.join(os.homedir(), ".claude", "settings.json");
const hookScript = path.resolve(process.cwd(), "scripts", "power-hook.mjs").replace(/\\/g, "/");
const MARKER = "power-hook.mjs";

if (!fs.existsSync(settingsPath)) {
  if (uninstall) {
    console.log("No ~/.claude/settings.json found; nothing to uninstall.");
    process.exit(0);
  }
  fs.mkdirSync(path.dirname(settingsPath), { recursive: true });
  fs.writeFileSync(settingsPath, "{}\n", "utf8");
}

const raw = fs.readFileSync(settingsPath, "utf8");
const settings = JSON.parse(raw);
if (!settings.hooks || typeof settings.hooks !== "object") {
  settings.hooks = {};
}

const hookMap = {
  UserPromptSubmit: "start",
  Stop: "end",
  StopFailure: "end",
  SessionEnd: "end",
};

function isPowerHookGroup(group) {
  return (
    group &&
    Array.isArray(group.hooks) &&
    group.hooks.some(
      (h) =>
        (typeof h.command === "string" && h.command.includes(MARKER)) ||
        (Array.isArray(h.args) && h.args.some((a) => String(a).includes(MARKER)))
    )
  );
}

for (const [eventName, action] of Object.entries(hookMap)) {
  const existing = Array.isArray(settings.hooks[eventName])
    ? settings.hooks[eventName]
    : [];

  // Remove any prior Power Manager hook entries (idempotent update / clean uninstall)
  const filtered = existing.filter((group) => !isPowerHookGroup(group));

  if (!uninstall) {
    filtered.push({
      hooks: [
        {
          type: "command",
          command: `node "${hookScript}" ${action} claude`,
          timeout: 5,
          async: true,
        },
      ],
    });
  }

  settings.hooks[eventName] = filtered;
}

fs.writeFileSync(settingsPath, JSON.stringify(settings, null, 2) + "\n", "utf8");

if (uninstall) {
  console.log(`Removed Power Manager hooks from ${settingsPath}`);
} else {
  console.log(`Installed Power Manager hooks in ${settingsPath}`);
  console.log(`  Events: ${Object.keys(hookMap).join(", ")}`);
  console.log(`  Script: ${hookScript}`);
}
