#!/usr/bin/env node
/**
 * Lightweight, fail-silent hook client for Power Manager (http://127.0.0.1:47831).
 *
 * Usage:
 *   node scripts/power-hook.mjs start [agent-name] [--id <session-id>] [--port <port>]
 *   node scripts/power-hook.mjs end   [agent-name] [--id <session-id>] [--port <port>]
 *
 * When invoked by Claude Code hooks, reads `session_id` from stdin JSON automatically.
 * Always exits 0 even if Power Manager is not running so it never blocks an agent.
 */
import http from "node:http";

const args = process.argv.slice(2);
const action = args[0] === "end" || args[0] === "stop" ? "end" : "start";
const agentName = args[1] && !args[1].startsWith("--") ? args[1] : "claude";

const getFlag = (name) => {
  const idx = args.indexOf(name);
  return idx !== -1 && args[idx + 1] ? args[idx + 1] : null;
};

const port = Number(getFlag("--port") || process.env.POWER_MANGER_PORT || 47831);
const explicitId = getFlag("--id");

function readStdinQuick() {
  return new Promise((resolve) => {
    if (process.stdin.isTTY) {
      resolve("");
      return;
    }
    let data = "";
    const timer = setTimeout(() => resolve(data), 150);
    process.stdin.setEncoding("utf8");
    process.stdin.on("data", (chunk) => {
      data += chunk;
    });
    process.stdin.on("end", () => {
      clearTimeout(timer);
      resolve(data);
    });
    process.stdin.on("error", () => {
      clearTimeout(timer);
      resolve("");
    });
  });
}

async function main() {
  let sessionId = explicitId;

  if (!sessionId) {
    const raw = await readStdinQuick();
    if (raw.trim()) {
      try {
        const parsed = JSON.parse(raw);
        if (parsed && typeof parsed.session_id === "string" && parsed.session_id) {
          sessionId = parsed.session_id;
        }
      } catch {
        // Ignore non-JSON stdin
      }
    }
  }

  const id = sessionId || agentName;
  const payload = JSON.stringify({ id, name: agentName });

  await new Promise((resolve) => {
    const req = http.request(
      {
        hostname: "127.0.0.1",
        port,
        path: `/agent/${action}`,
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          "Content-Length": Buffer.byteLength(payload),
        },
        timeout: 500,
      },
      (res) => {
        res.resume();
        res.on("end", resolve);
      }
    );
    req.on("timeout", () => {
      req.destroy();
      resolve();
    });
    req.on("error", resolve);
    req.write(payload);
    req.end();
  });
}

main().finally(() => process.exit(0));
