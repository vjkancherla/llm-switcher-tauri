use crate::config;
use crate::server;
use crate::state::{self, CurrentMeta};
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};

/// Serializes switches so two clicks can't race each other's stop/spawn.
pub struct AppState {
    pub lock: Mutex<()>,
}

#[tauri::command]
pub fn list_models() -> Result<Value, String> {
    let cfg = config::load()?;
    let current = state::running().1.map(|m| m.name);
    let models: Vec<Value> = cfg
        .models
        .iter()
        .map(|m| {
            json!({
                "name": m.name,
                "source": m.hf.as_ref().or(m.path.as_ref()).cloned().unwrap_or_default(),
                "agentic": m.agentic,
                "loaded": current.as_deref() == Some(m.name.as_str()),
            })
        })
        .collect();
    Ok(json!({
        "models": models,
        "current": current,
        "host": cfg.defaults.host,
        "port": cfg.defaults.port,
    }))
}

#[tauri::command]
pub fn status() -> Result<Value, String> {
    let cfg = config::load()?;
    let (pid, meta) = state::running();
    let pid = match pid {
        Some(p) => p,
        None => return Ok(Value::Null),
    };
    let m = meta.unwrap_or(CurrentMeta {
        name: "llama-server".to_string(),
        pid,
        alias: None,
        started: state::now(),
        log: String::new(),
    });
    let host = &cfg.defaults.host;
    let port = cfg.defaults.port;
    Ok(json!({
        "name": m.name,
        "pid": pid,
        "ready": server::health_ok(host, port),
        "ids": server::served_ids(host, port),
        "uptime": (state::now() - m.started) as u64,
        "url": format!("http://{host}:{port}"),
    }))
}

#[tauri::command]
pub fn switch_model(
    app: AppHandle,
    app_state: State<'_, AppState>,
    name: String,
) -> Result<Value, String> {
    let _guard = app_state
        .lock
        .lock()
        .map_err(|_| "another switch is already in progress".to_string())?;

    let cfg = config::load()?;
    let model = config::find_model(&cfg, &name)?;
    let (seconds, ids) = server::launch(&cfg, model, move |ev| {
        let _ = app.emit("switch-event", ev);
    })?;

    let alias = state::running()
        .1
        .and_then(|m| m.alias)
        .or_else(|| model.alias.clone())
        .or_else(|| cfg.defaults.alias.clone());
    Ok(json!({
        "name": name,
        "seconds": seconds,
        "ids": ids,
        "alias": alias,
        "url": format!("http://{}:{}", cfg.defaults.host, cfg.defaults.port),
    }))
}

#[tauri::command]
pub fn stop_server() -> Result<Value, String> {
    let cfg = config::load()?;
    server::stop(&cfg)?;
    Ok(json!({ "stopped": true }))
}

#[tauri::command]
pub fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
pub fn hide_window(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("main") {
        w.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}
