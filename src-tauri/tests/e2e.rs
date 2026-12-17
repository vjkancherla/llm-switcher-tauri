//! End-to-end and parity tests for the Rust switcher core.
//! Run serially: `cargo test --all-targets -- --test-threads=1`
use llm_switcher_lib::{config, server, state};
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> PathBuf {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    // Canonicalize so Rust paths match Python's Path.resolve() (/var -> /private/var).
    let base = fs::canonicalize(std::env::temp_dir()).unwrap();
    let dir = base.join(format!("llm-switch-e2e-{tag}-{seed}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn free_port() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.local_addr().unwrap().port()
}

fn make_fake_binary(dir: &Path, port: u16) -> PathBuf {
    let bin = dir.join("llama.cpp/build/bin");
    fs::create_dir_all(&bin).unwrap();
    let script = r#"#!/usr/bin/env python3
import http.server, json
PORT = PLACEHOLDER
class H(http.server.BaseHTTPRequestHandler):
    def reply(self, body, ctype=None):
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        if ctype:
            self.send_header("Content-Type", ctype)
        self.end_headers()
        self.wfile.write(body)
    def do_GET(self):
        if self.path == "/health":
            self.reply(b"ok")
        elif self.path == "/v1/models":
            self.reply(json.dumps({"data": [{"id": "local-model"}]}).encode(), "application/json")
        else:
            self.reply(b"{}", "application/json")
    def do_POST(self):
        n = int(self.headers.get("Content-Length", "0"))
        req = json.loads(self.rfile.read(n) or b"{}")
        text = req.get("messages", [{}])[-1].get("content", "")
        body = json.dumps({"choices": [{"message": {"role": "assistant", "content": "pong:" + text}}]}).encode()
        self.reply(body, "application/json")
    def log_message(self, *args):
        pass
http.server.HTTPServer(("127.0.0.1", PORT), H).serve_forever()
"#
    .replace("PLACEHOLDER", &port.to_string());
    let path = bin.join("llama-server");
    fs::write(&path, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    path.parent().unwrap().parent().unwrap().parent().unwrap().to_path_buf()
}

fn write_config(dir: &Path, port: u16, names: &[&str], gguf: &Path) -> PathBuf {
    let models: Vec<Value> = names
        .iter()
        .map(|n| {
            json!({
                "name": n,
                "path": gguf.to_string_lossy(),
                "args": "--temp 0",
            })
        })
        .collect();
    let cfg = json!({
        "defaults": {
            "alias": "local-model",
            "host": "127.0.0.1",
            "port": port,
            "startup_timeout": 20,
            "args": "",
        },
        "models": models,
    });
    let path = dir.join("models.json");
    fs::write(&path, serde_json::to_string_pretty(&cfg).unwrap()).unwrap();
    path
}

fn post_chat(port: u16, prompt: &str) -> String {
    let body = json!({
        "model": "local-model",
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": 16,
        "temperature": 0,
    })
    .to_string();
    let addr = format!("127.0.0.1:{port}")
        .to_socket_addrs()
        .unwrap()
        .next()
        .unwrap();
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let req = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).unwrap();
    let mut resp = String::new();
    s.read_to_string(&mut resp).unwrap();
    let payload = resp.split_once("\r\n\r\n").unwrap().1;
    let v: Value = serde_json::from_str(payload).unwrap();
    v["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[test]
fn version_files_agree() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let pkg: Value =
        serde_json::from_str(&fs::read_to_string(root.join("package.json")).unwrap()).unwrap();
    let wanted = pkg["version"].as_str().unwrap();
    let cargo = fs::read_to_string(root.join("src-tauri/Cargo.toml")).unwrap();
    let cargo_v = cargo
        .lines()
        .find(|l| l.starts_with("version = "))
        .and_then(|l| l.split('"').nth(1))
        .unwrap();
    let tauri: Value =
        serde_json::from_str(&fs::read_to_string(root.join("src-tauri/tauri.conf.json")).unwrap())
            .unwrap();
    assert_eq!(cargo_v, wanted);
    assert_eq!(tauri["version"].as_str().unwrap(), wanted);
}

#[test]
fn release_bump_auto_increments_patch() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let out = Command::new("node")
        .arg(root.join("scripts/bump-version.mjs"))
        .arg("--dry-run")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "bump helper failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let parse = |s: &str| {
        s.split('.')
            .take(3)
            .map(|n| n.parse::<u64>().unwrap())
            .collect::<Vec<_>>()
    };
    let current = parse(v["current"].as_str().unwrap());
    let next = parse(v["next"].as_str().unwrap());
    assert_eq!(next[0], current[0]);
    assert_eq!(next[1], current[1]);
    assert_eq!(next[2], current[2] + 1);
}

#[test]
fn fake_server_full_lifecycle() {
    let dir = temp_dir("lifecycle");
    let port = free_port();
    let llama_root = make_fake_binary(&dir, port);
    let gguf = dir.join("fake.gguf");
    fs::write(&gguf, b"not a real model").unwrap();
    let cfg_path = write_config(&dir, port, &["alpha", "beta", "gamma"], &gguf);

    std::env::set_var("LLM_SWITCH_CONFIG", &cfg_path);
    std::env::set_var("LLM_SWITCH_STATE", dir.join("state"));
    std::env::set_var("LLM_SWITCH_LLAMA_DIR", &llama_root);

    let cfg = config::load().unwrap();
    let events = Arc::new(Mutex::new(Vec::new()));

    // 1. Launch alpha and get a real HTTP chat completion back.
    let sink = Arc::clone(&events);
    let (_, ids) = server::launch(&cfg, &cfg.models[0], move |e| {
        sink.lock().unwrap().push(e.event_name())
    })
    .unwrap();
    assert_eq!(ids, vec!["local-model"]);
    assert_eq!(post_chat(port, "one").as_str(), "pong:one");
    assert!(state::running().0.is_some());
    assert_eq!(events.lock().unwrap().first().copied(), Some("starting"));

    // 2. Kill it, confirm the port is free and state is gone.
    server::stop(&cfg).unwrap();
    assert!(state::running().0.is_none());
    assert!(!server::port_busy("127.0.0.1", port));

    // 3. Launch a different model and chat again.
    let (_, ids) = server::launch(&cfg, &cfg.models[1], |_| {}).unwrap();
    assert_eq!(ids, vec!["local-model"]);
    assert_eq!(post_chat(port, "two").as_str(), "pong:two");
    assert_eq!(state::running().1.unwrap().name, "beta");

    // 4. Switch straight to a third model (this stops beta) and chat again.
    let (_, ids) = server::launch(&cfg, &cfg.models[2], |_| {}).unwrap();
    assert_eq!(ids, vec!["local-model"]);
    assert_eq!(post_chat(port, "three").as_str(), "pong:three");
    assert_eq!(state::running().1.unwrap().name, "gamma");

    server::stop(&cfg).unwrap();
    assert!(state::running().0.is_none());
    assert!(!server::port_busy("127.0.0.1", port));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn argv_parity_with_python_switcher() {
    let python_llm = std::env::var("LLM_SWITCHER_PYTHON_LLM").unwrap_or_else(|_| {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("local-llm-switcher/llm")
            .to_string_lossy()
            .into_owned()
    });
    if !Path::new(&python_llm).exists() {
        eprintln!("skipping parity: no python switcher at {python_llm}");
        return;
    }

    let dir = temp_dir("parity");
    let port = free_port();
    let llama_root = make_fake_binary(&dir, port);
    let path_model = dir.join("model-Q4.gguf");
    let mmproj = dir.join("mmproj-BF16.gguf");
    fs::write(&path_model, b"x").unwrap();
    fs::write(&mmproj, b"x").unwrap();

    // Deliberately mix: hf, local path, globbed mmproj, quoted args, alias override.
    let cfg = json!({
        "defaults": {
            "alias": "local-model",
            "host": "127.0.0.1",
            "port": port,
            "startup_timeout": 20,
            "args": "-ngl 999 --alias \"two names\" -c 256",
        },
        "models": [
            {"name": "hf-model", "hf": "user/repo:Q4_K_M", "args": "--temp 1.0 --top-k 20"},
            {
                "name": "path-model",
                "path": path_model.to_string_lossy(),
                "mmproj": dir.join("mmproj-*.gguf").to_string_lossy(),
                "args": "--mmproj-auto --temp 0.6",
                "alias": "override"
            },
            {"name": "plain", "path": path_model.to_string_lossy(), "agentic": false},
        ],
    });
    let cfg_path = dir.join("models.json");
    fs::write(&cfg_path, serde_json::to_string(&cfg).unwrap()).unwrap();

    std::env::set_var("LLM_SWITCH_CONFIG", &cfg_path);
    std::env::set_var("LLM_SWITCH_STATE", dir.join("state"));
    std::env::set_var("LLM_SWITCH_LLAMA_DIR", &llama_root);

    let loaded = config::load().unwrap();
    let rust: Vec<Value> = loaded
        .models
        .iter()
        .map(|m| {
            let (argv, _, alias) = server::build_argv(&loaded, m).unwrap();
            json!({"argv": argv, "alias": alias})
        })
        .collect();

    let py_script = r#"
import importlib.util, importlib.machinery, json, os
path = os.environ["LLM_SWITCHER_PYTHON_LLM"]
loader = importlib.machinery.SourceFileLoader("llm", path)
spec = importlib.util.spec_from_loader("llm", loader)
m = importlib.util.module_from_spec(spec); loader.exec_module(m)
d, models = m.load_config()
print(json.dumps([{"argv": m.build_argv(d, x)[0], "alias": m.build_argv(d, x)[2]} for x in models]))
"#;
    let out = Command::new("python3")
        .arg("-c")
        .arg(py_script)
        .env("LLM_SWITCHER_PYTHON_LLM", &python_llm)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "python parity helper failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let python: Value = serde_json::from_slice(&out.stdout).unwrap();

    assert_eq!(
        python,
        json!(rust),
        "Rust and Python build different llama-server argv"
    );
    fs::remove_dir_all(dir).unwrap();
}
