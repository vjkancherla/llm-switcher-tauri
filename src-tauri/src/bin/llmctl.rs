//! Headless test/debug harness for the switcher core. Not bundled in the app.
use llm_switcher_lib::{config, server, state};
use serde_json::json;
use std::collections::HashMap;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_else(|| "help".to_string());
    let result: Result<serde_json::Value, String> = match cmd.as_str() {
        "version" => Ok(json!(env!("CARGO_PKG_VERSION"))),
        "argv" => {
            let name = args.next().expect("usage: llmctl argv NAME");
            let cfg = config::load()?;
            let m = config::find_model(&cfg, &name)?;
            let (argv, cwd, alias) = server::build_argv(&cfg, m)?;
            Ok(json!({
                "argv": argv,
                "cwd": cwd.to_string_lossy(),
                "alias": alias,
            }))
        }
        "list" => {
            let cfg = config::load()?;
            let current = state::running().1.map(|m| m.name);
            let models: Vec<_> = cfg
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
        "status" => {
            let cfg = config::load()?;
            let (pid, meta) = state::running();
            if let Some(pid) = pid {
                let m = meta.unwrap_or(state::CurrentMeta {
                    name: "llama-server".to_string(),
                    pid,
                    alias: None,
                    started: state::now(),
                    log: String::new(),
                });
                Ok(json!({
                    "name": m.name,
                    "pid": pid,
                    "ready": server::health_ok(&cfg.defaults.host, cfg.defaults.port),
                    "ids": server::served_ids(&cfg.defaults.host, cfg.defaults.port),
                    "url": format!("http://{}:{}", cfg.defaults.host, cfg.defaults.port),
                }))
            } else {
                Ok(json!(null))
            }
        }
        "switch" => {
            let name = args.next().expect("usage: llmctl switch NAME");
            let cfg = config::load()?;
            let m = config::find_model(&cfg, &name)?;
            let (seconds, ids) = server::launch(&cfg, m, |_| {})?;
            Ok(json!({ "name": name, "seconds": seconds, "ids": ids }))
        }
        "stop" => {
            let cfg = config::load()?;
            server::stop(&cfg)?;
            Ok(json!({ "stopped": true }))
        }
        "state" => {
            let (pid, meta) = state::running();
            let mut out = HashMap::new();
            out.insert("pid", json!(pid));
            out.insert("meta", json!(meta));
            Ok(json!(out))
        }
        _ => {
            eprintln!("usage: llmctl <version|list|status|argv NAME|switch NAME|stop|state>");
            std::process::exit(2);
        }
    };

    match result {
        Ok(v) => println!("{}", v),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
    Ok(())
}
