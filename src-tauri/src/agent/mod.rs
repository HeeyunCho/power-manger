use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration as StdDuration;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

const BUSY_CPU_THRESHOLD: f32 = 1.5;
const HOOK_TTL_HOURS: i64 = 4;
const MAX_HOOK_SESSIONS: usize = 64;
const MAX_CONCURRENT_HOOK_CONNS: usize = 16;

const IGNORED_IDLE_CHILDREN: &[&str] = &[
    "conhost",
    "openconsole",
    "cmd",
    "powershell",
    "pwsh",
    "bash",
    "sh",
    "zsh",
    "fish",
    "login",
    "osascript",
    "caffeinate",
    "wslhost",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedAgent {
    pub name: String,
    pub pid: u32,
    pub source: String, // "process" | "hook"
    pub busy: bool,
    pub cpu_percent: f32,
    pub active_children: usize,
}

#[derive(Debug, Clone)]
struct HookSession {
    id: String,
    name: String,
    started_at: DateTime<Utc>,
}

#[derive(Clone, Default)]
pub struct HookRegistry {
    sessions: Arc<Mutex<HashMap<String, HookSession>>>,
}

impl HookRegistry {
    pub fn start_session(&self, id: String, name: String) {
        let mut map = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        if map.len() >= MAX_HOOK_SESSIONS && !map.contains_key(&id) {
            // Evict oldest session to keep memory strictly bounded
            if let Some(oldest_key) = map
                .iter()
                .min_by_key(|(_, v)| v.started_at)
                .map(|(k, _)| k.clone())
            {
                map.remove(&oldest_key);
            }
        }
        map.insert(
            id.clone(),
            HookSession {
                id,
                name,
                started_at: Utc::now(),
            },
        );
    }

    pub fn end_session(&self, id: &str) {
        let mut map = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        if id == "*" {
            map.clear();
        } else {
            map.remove(id);
        }
    }

    pub fn active_agents(&self) -> Vec<DetectedAgent> {
        let now = Utc::now();
        let cutoff = now - Duration::hours(HOOK_TTL_HOURS);
        let mut map = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, s| s.started_at > cutoff);
        map.values()
            .map(|s| DetectedAgent {
                name: format!("{} (hook:{})", s.name, s.id),
                pid: 0,
                source: "hook".to_string(),
                busy: true,
                cpu_percent: 0.0,
                active_children: 0,
            })
            .collect()
    }
}

pub struct AgentDetector {
    sys: System,
    self_pid: u32,
}

impl AgentDetector {
    pub fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_cmd(UpdateKind::OnlyIfNotSet),
        );
        Self {
            sys,
            self_pid: std::process::id(),
        }
    }

    /// Scan processes + active hook sessions and return `(busy_agents, idle_agents)`.
    pub fn scan(
        &mut self,
        targets: &[String],
        hooks: &HookRegistry,
    ) -> (Vec<DetectedAgent>, Vec<DetectedAgent>) {
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_cmd(UpdateKind::OnlyIfNotSet),
        );

        let normalized_targets: Vec<String> = targets
            .iter()
            .map(|t| t.trim().to_lowercase())
            .filter(|t| !t.is_empty())
            .collect();

        // Build parent -> children adjacency map
        let mut children_map: HashMap<Pid, Vec<Pid>> = HashMap::new();
        for (pid, proc_) in self.sys.processes() {
            if let Some(parent) = proc_.parent() {
                children_map.entry(parent).or_default().push(*pid);
            }
        }

        let mut busy_agents = hooks.active_agents();
        let mut idle_agents = Vec::new();
        let mut seen_pids: HashSet<u32> = HashSet::new();

        for (pid, proc_) in self.sys.processes() {
            let pid_u32 = pid.as_u32();
            if pid_u32 == self.self_pid || seen_pids.contains(&pid_u32) {
                continue;
            }

            let proc_name = proc_
                .name()
                .to_string_lossy()
                .to_lowercase();
            let proc_base = proc_name.trim_end_matches(".exe");

            // Fast path: direct process name match avoids allocating cmdline strings (~95% of processes)
            let matched_target = match_direct_target(proc_base, &normalized_targets).or_else(|| {
                if is_script_runtime(proc_base) {
                    let cmd_joined = proc_
                        .cmd()
                        .iter()
                        .map(|s| s.to_string_lossy().to_lowercase())
                        .collect::<Vec<_>>()
                        .join(" ");
                    match_runtime_cmd(&cmd_joined, &normalized_targets)
                } else {
                    None
                }
            });
            let Some(target_label) = matched_target else {
                continue;
            };

            seen_pids.insert(pid_u32);

            // Walk process subtree to measure aggregate CPU & active worker children
            let (total_cpu, active_children) =
                measure_subtree(&self.sys, &children_map, *pid, proc_.cpu_usage());

            let is_busy = total_cpu >= BUSY_CPU_THRESHOLD || active_children > 0;
            let detected = DetectedAgent {
                name: target_label,
                pid: pid_u32,
                source: "process".to_string(),
                busy: is_busy,
                cpu_percent: (total_cpu * 10.0).round() / 10.0,
                active_children,
            };

            if is_busy {
                busy_agents.push(detected);
            } else {
                idle_agents.push(detected);
            }
        }

        (busy_agents, idle_agents)
    }
}

fn is_script_runtime(proc_base: &str) -> bool {
    matches!(proc_base, "node" | "bun" | "deno" | "python" | "python3")
}

fn match_direct_target(proc_base: &str, targets: &[String]) -> Option<String> {
    for target in targets {
        if proc_base == target
            || (proc_base.starts_with(target.as_str())
                && proc_base.as_bytes().get(target.len()) == Some(&b'-'))
        {
            return Some(target.clone());
        }
    }
    None
}

fn match_runtime_cmd(cmd_joined: &str, targets: &[String]) -> Option<String> {
    for target in targets {
        if cmd_contains_token(cmd_joined, target) {
            return Some(target.clone());
        }
    }
    None
}

#[cfg(test)]
fn match_target(proc_name: &str, cmd_joined: &str, targets: &[String]) -> Option<String> {
    match_direct_target(proc_name, targets).or_else(|| {
        if is_script_runtime(proc_name) {
            match_runtime_cmd(cmd_joined, targets)
        } else {
            None
        }
    })
}

fn cmd_contains_token(cmd: &str, target: &str) -> bool {
    cmd.split(|c: char| {
        c.is_whitespace() || c == '/' || c == '\\' || c == '"' || c == '\'' || c == '@'
    })
    .any(|part| {
        let cleaned = part
            .trim_end_matches(".js")
            .trim_end_matches(".mjs")
            .trim_end_matches(".cmd");
        cleaned == target
            || (cleaned.starts_with(target) && cleaned.as_bytes().get(target.len()) == Some(&b'-'))
    })
}

fn measure_subtree(
    sys: &System,
    children_map: &HashMap<Pid, Vec<Pid>>,
    root: Pid,
    root_cpu: f32,
) -> (f32, usize) {
    let mut total_cpu = root_cpu;
    let mut active_children = 0usize;
    let mut stack: Vec<Pid> = children_map.get(&root).cloned().unwrap_or_default();
    let mut visited: HashSet<Pid> = HashSet::new();
    visited.insert(root);

    while let Some(child_pid) = stack.pop() {
        if !visited.insert(child_pid) {
            continue;
        }
        if let Some(child_proc) = sys.process(child_pid) {
            let cpu = child_proc.cpu_usage();
            total_cpu += cpu;
            let cname = child_proc
                .name()
                .to_string_lossy()
                .to_lowercase()
                .trim_end_matches(".exe")
                .to_string();
            if !IGNORED_IDLE_CHILDREN.contains(&cname.as_str()) {
                active_children += 1;
            }
        }
        if let Some(grand_children) = children_map.get(&child_pid) {
            stack.extend(grand_children.iter().copied());
        }
    }

    (total_cpu, active_children)
}

#[derive(Deserialize)]
struct HookPayload {
    id: Option<String>,
    name: Option<String>,
}

/// Start a tiny localhost-only HTTP hook server for deterministic agent start/end signals.
/// Endpoints:
/// - POST /agent/start  (body: {"id":"...", "name":"claude"} or query ?id=...&name=...)
/// - POST /agent/end    (body: {"id":"..."} or query ?id=...)
/// - GET  /status       (returns active hook sessions)
pub fn spawn_hook_server(port: u16, hooks: HookRegistry) {
    tauri::async_runtime::spawn(async move {
        let addr = format!("127.0.0.1:{port}");
        let Ok(listener) = TcpListener::bind(&addr).await else {
            eprintln!("[power-manger] Hook server could not bind to {addr}");
            return;
        };

        let sem = Arc::new(Semaphore::new(MAX_CONCURRENT_HOOK_CONNS));

        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                continue;
            };
            let Ok(permit) = sem.clone().try_acquire_owned() else {
                drop(socket);
                continue;
            };
            let hooks = hooks.clone();
            tokio::spawn(async move {
                let _permit = permit;
                let mut buf = [0u8; 4096];
                let Ok(Ok(n)) = tokio::time::timeout(
                    StdDuration::from_secs(2),
                    socket.read(&mut buf),
                )
                .await
                else {
                    return;
                };
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&buf[..n]);
                let (status_line, body) = handle_http_request(&req, &hooks);
                let resp = format!(
                    "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = tokio::time::timeout(
                    StdDuration::from_secs(2),
                    socket.write_all(resp.as_bytes()),
                )
                .await;
            });
        }
    });
}

fn handle_http_request(req: &str, hooks: &HookRegistry) -> (&'static str, String) {
    let first_line = req.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let full_path = parts.next().unwrap_or("/");
    let (path, query) = full_path.split_once('?').unwrap_or((full_path, ""));

    let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("").trim();
    let payload: Option<HookPayload> = if !body_str.is_empty() {
        serde_json::from_str(body_str).ok()
    } else {
        None
    };

    let q_param = |key: &str| -> Option<String> {
        query.split('&').find_map(|pair| {
            let (k, v) = pair.split_once('=')?;
            if k == key && !v.is_empty() {
                Some(v.to_string())
            } else {
                None
            }
        })
    };

    match (method, path) {
        ("POST", "/agent/start") | ("GET", "/agent/start") => {
            let id = payload
                .as_ref()
                .and_then(|p| p.id.clone())
                .or_else(|| q_param("id"))
                .unwrap_or_else(|| "default".to_string());
            let name = payload
                .as_ref()
                .and_then(|p| p.name.clone())
                .or_else(|| q_param("name"))
                .unwrap_or_else(|| "agent".to_string());
            hooks.start_session(id.clone(), name.clone());
            (
                "200 OK",
                serde_json::json!({ "ok": true, "event": "start", "id": id, "name": name })
                    .to_string(),
            )
        }
        ("POST", "/agent/end")
        | ("POST", "/agent/stop")
        | ("GET", "/agent/end")
        | ("GET", "/agent/stop") => {
            let id = payload
                .as_ref()
                .and_then(|p| p.id.clone())
                .or_else(|| q_param("id"))
                .unwrap_or_else(|| "default".to_string());
            hooks.end_session(&id);
            (
                "200 OK",
                serde_json::json!({ "ok": true, "event": "end", "id": id }).to_string(),
            )
        }
        ("GET", "/status") => {
            let active = hooks.active_agents();
            (
                "200 OK",
                serde_json::json!({ "ok": true, "activeHooks": active }).to_string(),
            )
        }
        _ => (
            "404 Not Found",
            serde_json::json!({ "ok": false, "error": "not_found" }).to_string(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_direct_and_node_wrapped_agents() {
        let targets = vec!["claude".to_string(), "codex".to_string(), "agy".to_string()];
        assert_eq!(match_target("agy", "", &targets), Some("agy".to_string()));
        assert_eq!(
            match_target(
                "node",
                "node C:\\Users\\me\\AppData\\Roaming\\npm\\node_modules\\@anthropic-ai\\claude\\cli.js",
                &targets
            ),
            Some("claude".to_string())
        );
        assert_eq!(match_target("notepad", "notepad foo.txt", &targets), None);
    }

    #[test]
    fn matches_macos_homebrew_and_bare_binary_agents() {
        let targets = vec![
            "claude".to_string(),
            "codex".to_string(),
            "gemini".to_string(),
        ];
        assert_eq!(
            match_target(
                "node",
                "node /opt/homebrew/lib/node_modules/@anthropic-ai/claude-code/cli.js",
                &targets
            ),
            Some("claude".to_string())
        );
        assert_eq!(
            match_target(
                "node",
                "node /usr/local/lib/node_modules/@google/gemini-cli/dist/index.js",
                &targets
            ),
            Some("gemini".to_string())
        );
        assert_eq!(
            match_target("codex", "/opt/homebrew/bin/codex", &targets),
            Some("codex".to_string())
        );
        assert_eq!(
            match_target("node", "node /usr/local/bin/claudette.js", &targets),
            None
        );
    }

    #[test]
    fn hook_server_handles_start_status_and_end() {
        let hooks = HookRegistry::default();
        let (st, _) = handle_http_request(
            "POST /agent/start HTTP/1.1\r\nHost: localhost\r\n\r\n{\"id\":\"t1\",\"name\":\"claude\"}",
            &hooks,
        );
        assert_eq!(st, "200 OK");
        assert_eq!(hooks.active_agents().len(), 1);

        let (st2, _) = handle_http_request(
            "POST /agent/end?id=t1 HTTP/1.1\r\nHost: localhost\r\n\r\n",
            &hooks,
        );
        assert_eq!(st2, "200 OK");
        assert_eq!(hooks.active_agents().len(), 0);
    }
}
