use crate::config::{expand_tilde, home};
use crate::server::{alive, is_llama};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurrentMeta {
    pub name: String,
    pub pid: i32,
    pub alias: Option<String>,
    pub started: f64,
    pub log: String,
}

pub fn state_dir() -> PathBuf {
    if let Ok(p) = env::var("LLM_SWITCH_STATE") {
        return expand_tilde(&p);
    }
    home().join(".local/state/llm-switch")
}

fn pidfile() -> PathBuf {
    state_dir().join("server.pid")
}

fn current_file() -> PathBuf {
    state_dir().join("current.json")
}

pub fn clear() {
    let _ = fs::remove_file(pidfile());
    let _ = fs::remove_file(current_file());
}

pub fn running() -> (Option<i32>, Option<CurrentMeta>) {
    let text = match fs::read_to_string(pidfile()) {
        Ok(t) => t,
        Err(_) => return (None, None),
    };
    let pid = match text.trim().parse::<i32>() {
        Ok(p) => p,
        Err(_) => {
            clear();
            return (None, None);
        }
    };
    if !alive(pid) || !is_llama(pid) {
        clear();
        return (None, None);
    }
    let meta = fs::read_to_string(current_file())
        .ok()
        .and_then(|s| serde_json::from_str::<CurrentMeta>(&s).ok());
    (Some(pid), meta)
}

pub fn write_current(meta: &CurrentMeta) -> Result<(), String> {
    fs::create_dir_all(state_dir()).map_err(|e| e.to_string())?;
    fs::write(pidfile(), meta.pid.to_string()).map_err(|e| e.to_string())?;
    fs::write(
        current_file(),
        serde_json::to_string(meta).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}
