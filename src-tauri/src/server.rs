use crate::config::{self, Config, Model};
use crate::state::{self, CurrentMeta};
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum SwitchEvent {
    Starting {
        name: String,
        alias: Option<String>,
    },
    Progress {
        elapsed: u64,
    },
    Ready {
        seconds: u64,
        ids: Vec<String>,
        alias: Option<String>,
    },
}

pub fn alive(pid: i32) -> bool {
    if unsafe { libc::kill(pid, 0) } == 0 {
        return true;
    }
    matches!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::EPERM)
    )
}

pub fn is_llama(pid: i32) -> bool {
    #[cfg(target_os = "linux")]
    if let Ok(cmd) = fs::read_to_string(format!("/proc/{pid}/cmdline")) {
        return cmd.contains("llama-server");
    }

    match Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "command="])
        .output()
    {
        Ok(out) => String::from_utf8_lossy(&out.stdout).contains("llama-server"),
        Err(_) => alive(pid),
    }
}

fn probe_host(host: &str) -> &str {
    if host == "0.0.0.0" || host == "::" {
        "127.0.0.1"
    } else {
        host
    }
}

fn addr(host: &str, port: u16) -> Option<std::net::SocketAddr> {
    format!("{}:{}", probe_host(host), port)
        .to_socket_addrs()
        .ok()?
        .next()
}

pub fn port_busy(host: &str, port: u16) -> bool {
    match addr(host, port) {
        Some(a) => TcpStream::connect_timeout(&a, Duration::from_millis(500)).is_ok(),
        None => false,
    }
}

fn http_get(host: &str, port: u16, path: &str) -> Option<(u16, String)> {
    let a = addr(host, port)?;
    let mut stream = TcpStream::connect_timeout(&a, Duration::from_secs(2)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    stream.set_write_timeout(Some(Duration::from_secs(2))).ok()?;
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {}:{}\r\nConnection: close\r\n\r\n",
        probe_host(host),
        port
    );
    stream.write_all(request.as_bytes()).ok()?;
    let mut response = String::new();
    stream.read_to_string(&mut response).ok()?;
    let status = response
        .lines()
        .next()?
        .split_whitespace()
        .nth(1)?
        .parse::<u16>()
        .ok()?;
    let body = response
        .split_once("\r\n\r\n")
        .map(|(_, b)| b.to_string())
        .unwrap_or_default();
    Some((status, body))
}

pub fn health_ok(host: &str, port: u16) -> bool {
    matches!(http_get(host, port, "/health"), Some((200, _)))
}

pub fn served_ids(host: &str, port: u16) -> Vec<String> {
    let (status, body) = match http_get(host, port, "/v1/models") {
        Some(v) => v,
        None => return Vec::new(),
    };
    if status != 200 {
        return Vec::new();
    }
    let parsed: serde_json::Value = match serde_json::from_str(&body) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    parsed["data"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|m| m["id"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn wait_until<F: Fn() -> bool>(predicate: F, secs: u64) -> bool {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        if predicate() {
            return true;
        }
        thread::sleep(Duration::from_millis(250));
    }
    predicate()
}

pub fn tail(path: &Path, n: usize) -> String {
    match fs::read_to_string(path) {
        Ok(s) => s
            .lines()
            .rev()
            .take(n)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n"),
        Err(_) => "(no log)".to_string(),
    }
}

pub fn build_argv(
    cfg: &Config,
    m: &Model,
) -> Result<(Vec<String>, std::path::PathBuf, Option<String>), String> {
    let root = config::llama_root(cfg)?;
    let binary = root.join("build/bin/llama-server");
    if !binary.exists() {
        return Err(format!(
            "llama-server not found at {}\nset 'llama_cpp_dir' in models.json, or set LLM_SWITCH_LLAMA_DIR",
            binary.display()
        ));
    }

    let mut argv = vec![binary.to_string_lossy().into_owned()];
    if m.hf.is_some() && m.path.is_some() {
        return Err(format!(
            "model '{}': set either 'hf' or 'path', not both",
            m.name
        ));
    }
    if let Some(hf) = &m.hf {
        argv.push("-hf".into());
        argv.push(hf.clone());
    } else if let Some(path) = &m.path {
        argv.push("-m".into());
        argv.push(
            config::resolve_path(path, &m.name)?
                .to_string_lossy()
                .into_owned(),
        );
    } else {
        return Err(format!("model '{}': needs an 'hf' or a 'path'", m.name));
    }
    if let Some(mmproj) = &m.mmproj {
        argv.push("--mmproj".into());
        argv.push(
            config::resolve_path(mmproj, &m.name)?
                .to_string_lossy()
                .into_owned(),
        );
    }

    argv.extend(config::split_args(&cfg.defaults.args));
    if let Some(args) = &m.args {
        argv.extend(config::split_args(args));
    }

    let alias = m
        .alias
        .clone()
        .or_else(|| cfg.defaults.alias.clone());
    if let Some(a) = &alias {
        argv.push("--alias".into());
        argv.push(a.clone());
    }
    argv.push("--host".into());
    argv.push(cfg.defaults.host.clone());
    argv.push("--port".into());
    argv.push(cfg.defaults.port.to_string());

    Ok((argv, root, alias))
}

pub fn stop(cfg: &Config) -> Result<(), String> {
    let pid_opt = state::running().0;
    if let Some(pid) = pid_opt {
        unsafe {
            libc::kill(pid, libc::SIGTERM);
        }
        if !wait_until(|| !alive(pid), 15) {
            unsafe {
                libc::kill(pid, libc::SIGKILL);
            }
            wait_until(|| !alive(pid), 5);
        }
    }
    state::clear();

    if port_busy(&cfg.defaults.host, cfg.defaults.port) {
        if !wait_until(
            || !port_busy(&cfg.defaults.host, cfg.defaults.port),
            30,
        ) {
            return Err(format!(
                "port {} is still in use by something else.",
                cfg.defaults.port
            ));
        }
    }
    Ok(())
}

pub fn launch<F>(
    cfg: &Config,
    model: &Model,
    emit: F,
) -> Result<(u64, Vec<String>), String>
where
    F: Fn(SwitchEvent) + Send + Sync + 'static,
{
    let (argv, cwd, alias) = build_argv(cfg, model)?;
    stop(cfg)?;

    fs::create_dir_all(state::state_dir()).map_err(|e| e.to_string())?;
    let log_path = state::state_dir().join(format!("{}.log", model.name));
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|e| format!("cannot open log: {e}"))?;
    let err_log = log.try_clone().map_err(|e| e.to_string())?;

    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..])
        .current_dir(&cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(err_log));
    cmd.process_group(0);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to start llama-server: {e}"))?;
    let pid = child.id() as i32;

    state::write_current(&CurrentMeta {
        name: model.name.clone(),
        pid,
        alias: alias.clone(),
        started: state::now(),
        log: log_path.to_string_lossy().into_owned(),
    })?;

    // Reap the child in a dedicated thread; the exit status also tells us if
    // llama-server died before becoming healthy.
    let (tx, rx) = mpsc::channel::<std::io::Result<ExitStatus>>();
    thread::spawn(move || {
        let status = child.wait();
        let _ = tx.send(status);
    });

    emit(SwitchEvent::Starting {
        name: model.name.clone(),
        alias: alias.clone(),
    });

    let timeout = Duration::from_secs(cfg.defaults.startup_timeout);
    let start = Instant::now();
    let mut last_progress = 0u64;
    loop {
        if health_ok(&cfg.defaults.host, cfg.defaults.port) {
            break;
        }
        if let Ok(status) = rx.try_recv() {
            state::clear();
            let code = status.ok().and_then(|s| s.code()).unwrap_or(-1);
            return Err(format!(
                "llama-server exited with code {code}.\nLast lines of {}:\n{}",
                log_path.display(),
                tail(&log_path, 25)
            ));
        }
        let elapsed = start.elapsed();
        if elapsed > timeout {
            return Err(format!(
                "still not ready after {}s. It may still be downloading - watch the log at {}",
                cfg.defaults.startup_timeout,
                log_path.display()
            ));
        }
        let secs = elapsed.as_secs();
        if secs > last_progress {
            emit(SwitchEvent::Progress { elapsed: secs });
            last_progress = secs;
        }
        thread::sleep(Duration::from_millis(250));
    }

    let seconds = start.elapsed().as_secs();
    let ids = served_ids(&cfg.defaults.host, cfg.defaults.port);
    emit(SwitchEvent::Ready {
        seconds,
        ids: ids.clone(),
        alias: alias.clone(),
    });
    Ok((seconds, ids))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Defaults, Model};
    use std::env;
    use std::fs;
    use std::sync::{Arc, Mutex};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn launches_detects_health_and_stops() {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!("llm-switch-test-{seed}"));
        let bin_dir = dir.join("llama.cpp/build/bin");
        fs::create_dir_all(&bin_dir).unwrap();

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);

        // Named `llama-server` so the is_llama() guard recognises the process.
        let server = bin_dir.join("llama-server");
        let script = r#"#!/usr/bin/env python3
import http.server, json
PORT = PLACEHOLDER
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/health":
            body = b"ok"
        else:
            body = json.dumps({"data": [{"id": "local-model"}]}).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        if self.path != "/health":
            self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(body)
    def log_message(self, *args):
        pass
http.server.HTTPServer(("127.0.0.1", PORT), H).serve_forever()
"#
        .replace("PLACEHOLDER", &port.to_string());
        fs::write(&server, script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&server, fs::Permissions::from_mode(0o755)).unwrap();
        }

        let gguf = dir.join("fake.gguf");
        fs::write(&gguf, b"not a real model").unwrap();

        env::set_var("LLM_SWITCH_STATE", dir.join("state"));
        env::set_var("LLM_SWITCH_LLAMA_DIR", dir.join("llama.cpp"));

        let cfg = Config {
            defaults: Defaults {
                llama_cpp_dir: None,
                alias: Some("local-model".to_string()),
                host: "127.0.0.1".to_string(),
                port,
                startup_timeout: 15,
                args: String::new(),
            },
            models: vec![Model {
                name: "fake".to_string(),
                hf: None,
                path: Some(gguf.to_string_lossy().into_owned()),
                mmproj: None,
                args: None,
                alias: None,
                agentic: true,
            }],
        };

        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let (seconds, ids) = launch(&cfg, &cfg.models[0], move |ev| {
            sink.lock().unwrap().push(ev.event_name())
        })
        .unwrap();

        assert_eq!(ids, vec!["local-model"]);
        assert!(seconds < 15);
        let evs = Arc::try_unwrap(events).unwrap().into_inner().unwrap();
        assert_eq!(evs.first().copied(), Some("starting"));
        assert_eq!(evs.last().copied(), Some("ready"));
        assert!(state::running().0.is_some());
        assert!(health_ok("127.0.0.1", port));

        stop(&cfg).unwrap();
        assert!(state::running().0.is_none());
        assert!(!port_busy("127.0.0.1", port));

        fs::remove_dir_all(dir).unwrap();
    }
}

impl SwitchEvent {
    pub fn event_name(&self) -> &'static str {
        match self {
            SwitchEvent::Starting { .. } => "starting",
            SwitchEvent::Progress { .. } => "progress",
            SwitchEvent::Ready { .. } => "ready",
        }
    }
}
