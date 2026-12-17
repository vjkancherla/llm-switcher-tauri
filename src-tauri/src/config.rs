use glob::glob;
use serde::Deserialize;
use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::PathBuf;

fn default_host() -> String {
    "127.0.0.1".to_string()
}
fn default_port() -> u16 {
    8080
}
fn default_timeout() -> u64 {
    900
}
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct Defaults {
    pub llama_cpp_dir: Option<String>,
    pub alias: Option<String>,
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_timeout")]
    pub startup_timeout: u64,
    #[serde(default)]
    pub args: String,
}

impl Default for Defaults {
    fn default() -> Self {
        Self {
            llama_cpp_dir: None,
            alias: None,
            host: default_host(),
            port: default_port(),
            startup_timeout: default_timeout(),
            args: String::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Model {
    pub name: String,
    pub hf: Option<String>,
    pub path: Option<String>,
    pub mmproj: Option<String>,
    pub args: Option<String>,
    pub alias: Option<String>,
    #[serde(default = "default_true")]
    pub agentic: bool,
}

#[derive(Debug, Deserialize)]
struct RawConfig {
    #[serde(default)]
    defaults: Option<Defaults>,
    #[serde(default)]
    models: Vec<Model>,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub defaults: Defaults,
    pub models: Vec<Model>,
}

pub fn home() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub fn expand_tilde(spec: &str) -> PathBuf {
    if spec == "~" {
        return home();
    }
    if let Some(rest) = spec.strip_prefix("~/") {
        return home().join(rest);
    }
    PathBuf::from(spec)
}

pub fn config_path() -> PathBuf {
    if let Ok(p) = env::var("LLM_SWITCH_CONFIG") {
        return expand_tilde(&p);
    }
    home().join(".config/llm-switch/models.json")
}

fn strip_comments(text: &str) -> String {
    text.lines()
        .map(|ln| {
            if ln.trim_start().starts_with("//") {
                ""
            } else {
                ln
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn load() -> Result<Config, String> {
    let path = config_path();
    let text = fs::read_to_string(&path).map_err(|e| {
        format!(
            "no config at {}\ncreate it, or set LLM_SWITCH_CONFIG ({e})",
            path.display()
        )
    })?;
    let raw: RawConfig = serde_json::from_str(&strip_comments(&text))
        .map_err(|e| format!("{} is not valid JSON: {e}", path.display()))?;
    if raw.models.is_empty() {
        return Err(format!("{} defines no models", path.display()));
    }
    let mut seen = HashSet::new();
    for m in &raw.models {
        if m.name.trim().is_empty() {
            return Err("every model needs a 'name'".to_string());
        }
        if !seen.insert(m.name.as_str()) {
            return Err(format!("duplicate model name: {}", m.name));
        }
    }
    Ok(Config {
        defaults: raw.defaults.unwrap_or_default(),
        models: raw.models,
    })
}

pub fn find_model<'a>(cfg: &'a Config, name: &str) -> Result<&'a Model, String> {
    cfg.models
        .iter()
        .find(|m| m.name == name)
        .ok_or_else(|| {
            format!("no model named '{name}'. Run 'llm list' to see what's configured.")
        })
}

/// Expand ~ and a glob, insisting on exactly one match.
pub fn resolve_path(spec: &str, name: &str) -> Result<PathBuf, String> {
    let expanded = expand_tilde(spec);
    let pattern = expanded.to_string_lossy().into_owned();
    let mut hits: Vec<PathBuf> = glob(&pattern)
        .map_err(|e| format!("model '{name}': bad path pattern: {e}"))?
        .filter_map(Result::ok)
        .collect();
    hits.sort();
    match hits.len() {
        0 => Err(format!(
            "model '{name}': path matched nothing:\n       {spec}"
        )),
        1 => Ok(hits.remove(0)),
        n => Err(format!(
            "model '{name}': path is ambiguous, {n} matches:\n       {}",
            hits.iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join("\n       ")
        )),
    }
}

pub fn llama_root(cfg: &Config) -> Result<PathBuf, String> {
    let spec = env::var("LLM_SWITCH_LLAMA_DIR")
        .ok()
        .or_else(|| cfg.defaults.llama_cpp_dir.clone())
        .unwrap_or_else(|| ".".to_string());
    let p = expand_tilde(&spec);
    if p.is_absolute() {
        Ok(p)
    } else {
        Ok(env::current_dir()
            .map_err(|e| e.to_string())?
            .join(p))
    }
}

/// Shell-like word splitting for the `args` strings, matching shlex.split:
/// single/double quotes group words, backslash escapes the next character.
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in s.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' if quote != Some('\'') => escaped = true,
            '\'' | '"' => match quote {
                Some(q) if q == ch => quote = None,
                None => quote = Some(ch),
                _ => cur.push(ch),
            },
            c if c.is_whitespace() && quote.is_none() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_only_whole_line_comments() {
        let src = "// comment\n{\"a\": \"http://x/y\", \"b\": 1}\n  // another\n";
        let out = strip_comments(src);
        assert!(!out.contains("comment"));
        assert!(out.contains("http://x/y"));
    }

    #[test]
    fn splits_args_like_shlex() {
        assert_eq!(
            split_args("-t 8 --alias \"my model\" --path 'a b'"),
            vec!["-t", "8", "--alias", "my model", "--path", "a b"]
        );
    }
}
