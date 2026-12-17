# LLM Switcher (Tauri)

A native macOS app that swaps which model `llama-server` serves, with **a Dock
window and a menu-bar icon**. It is a standalone Rust reimplementation of the
switcher logic in the sibling `local-llm-switcher` repo — it does **not** call
the `llm` Python script.

Both apps use the same config and state files, so the old Automator launcher
can stay installed as a second option:

- config: `~/.config/llm-switch/models.json`
- state: `~/.local/state/llm-switch/`

Overridable with `LLM_SWITCH_CONFIG`, `LLM_SWITCH_STATE`, and
`LLM_SWITCH_LLAMA_DIR`, exactly as in the original tool.

## Contents

- [Install](#install)
- [Configure](#configure)
- [Configure OpenCode](#configure-opencode)
- [Configure Cline (legacy)](#configure-cline-legacy)
- [Use](#use)
- [Adding a model](#adding-a-model)
- [What it does](#what-it-does)
- [Look and interaction](#look-and-interaction)
- [Stack](#stack)
- [Versioning](#versioning)
- [Verify](#verify)
- [Notes](#notes)

## Install

```bash
npm install
npm run build:release
open "releases/v$(node -p 'require("./package.json").version')/LLM Switcher.app"
```

Or copy that `.app` to `/Applications` and drag it to the Dock. Development:
`npm run tauri dev`.

## Configure

Nothing to install into your shell: the app reads the same config file the
original switcher uses.

**1. Point at your llama.cpp build.** In `~/.config/llm-switch/models.json`,
edit `llama_cpp_dir` under `defaults` to wherever you built
[llama.cpp](https://github.com/ggml-org/llama.cpp). It must contain
`build/bin/llama-server`. A home-relative (`~/code/llama.cpp`) or absolute path
both work:

```json
"llama_cpp_dir": "~/code/llama.cpp"
```

Alternatively set `LLM_SWITCH_LLAMA_DIR` in the environment; no config edit is
needed.

**2. Choose your models.** The bundled `models.json` is a starting point. Each
model loads from Hugging Face via `-hf` (a one-time download), or from a local
GGUF with `"path"`. Edit the `models` array to taste — see
[Adding a model](#adding-a-model).

Host is `127.0.0.1` and the port comes from `defaults.port` — `8050` in the
current config (the code falls back to `8080` only if `port` is absent). The app
shows the effective `http://host:port` in the window footer. State (PID, current model) lives in
`~/.local/state/llm-switch/`.

## Configure OpenCode

OpenCode is the recommended client here. Start a model from the app first:
select a row in the model list and press **Start**, then wait for the status
strip to show `Ready in Ns · local-model`.

Create or edit `opencode.jsonc` in your project, or globally at
`~/.config/opencode/opencode.jsonc`:

```jsonc title="opencode.jsonc"
{
  "$schema": "https://opencode.ai/config.json",
  "model": "local/local-model",
  "providers": {
    "local": {
      "name": "Local llama-server",
      "package": "@opencode/ai/providers/openai-compatible",
      "settings": {
        "baseURL": "http://127.0.0.1:8050/v1"
      },
      "models": {
        "local-model": {
          "name": "llama.cpp (local-model)",
          "capabilities": {
            "tools": true,
            "input": ["text", "image"],
            "output": ["text"]
          },
          "limit": {
            "context": 131072,
            "output": 32768
          }
        }
      }
    }
  }
}
```

- `local/local-model` is `<provider id>/<model key>`; the key is what
  llama-server reports at `/v1/models`. The shared config launches models with
  `--alias local-model`, so the key stays the same when you switch models in the
  app. If your config sets a different alias, use that key here instead.
- No API key is needed: llama-server does not require bearer auth, so
  `settings.apiKey` is omitted.
- Keep `image` in `capabilities.input` only for models with an `mmproj` vision
  projector. Match `limit.context` to the `-c` value in your `models.json`
  (131072 in the bundled defaults).
- Run `opencode` and select the model with `/models` if it isn't already active.
  Config changes reload live; `/reload` forces a full reload.
- The port in `baseURL` must match `port` in your config (8050 in the template).
  The app's footer shows the actual value; you can also check the running
  endpoint with `curl http://127.0.0.1:8050/v1/models`.

## Configure Cline (legacy)

If you still use Cline: start any model from the app, then in Cline:

- Provider: **OpenAI Compatible**
- Base URL: `http://127.0.0.1:8050/v1`
- API key: anything non-empty (`local`)
- Model ID: **`local-model`**

Then click **Done** and open a **new Cline task** — Cline caches the API config
when a task starts, so changes don't reach an already-open session.

That's it. With the shared config, every model launches with `--alias
local-model`, so `/v1/models` always reports the same id and Cline never needs
touching again. Because the id never changes, switching models in the app works
mid-session with no Cline reconfiguration. If your config sets a different
alias, use that as the Model ID instead.

If Cline rejects the model ID: check whether "use different models for Plan and
Act" is enabled under Features, since that's a second model setting that also
needs pointing at `local-model`.

The base URL port (`8050` here) must match `port` in your config. Change both
the config and this URL if you move off this port.

## Use

Everything happens in the window — there is no CLI to install:

- Click a model row to select it. The action button reads **Select model** with
  nothing selected, **Start** when no server is running, **Reload** for the
  model already serving, and **Switch to &lt;name&gt;** when a different model
  is loaded.
- Pressing it stops the current server, waits for the port to free, and launches
  the selected model. A reload of the already-loaded model asks for confirmation
  first.
- **Stop server** is enabled whenever a model is loaded and stops whichever
  server is recorded in the shared state files — including one started by the
  original Python app.
- The status strip shows `name · ready/loading · served ids` and a progress bar
  while loading; macOS notifications report "Loading…" and "Ready in Ns –
  serving …".
- The square in the title bar hides the window to the menu bar (it is a minus
  glyph, not a checkbox or a quit button). Left-clicking the menu-bar icon
  opens/focuses the window; its menu has **Open Switcher**, **Stop server**, and
  **Quit**. The Dock window stays available.

## Adding a model

Append to `models` in `~/.config/llm-switch/models.json`:

```json
{
  "name": "short-name",
  "hf": "user/repo:Q4_K_M",
  "args": "--temp 0.6 --top-k 20"
}
```

Use `"path"` instead of `"hf"` for a local GGUF; globs are allowed but must
resolve to exactly one file. Add `"mmproj"` for a vision projector (globs work
there too), and add `"--mmproj-auto"` to the model's `args` if your defaults
contain `--no-mmproj`:

```json
{
  "name": "qwen4-35b-vision",
  "hf": "unsloth/Qwen4-35B-A3B-GGUF:UD-Q4_K_M",
  "mmproj": "~/.cache/huggingface/hub/models--unsloth--Qwen4-35B-A3B-GGUF/snapshots/*/mmproj-BF16.gguf",
  "args": "--mmproj-auto --load-mode mmap+mlock --lazy-mode auto --temp 1.0 --top-k 20 --top-p 0.95"
}
```

For Qwen4, `--load-mode mmap+mlock --lazy-mode auto` reads the large n-gram
embedding table from SSD on demand instead of keeping it resident in RAM.

Add `"agentic": false` to flag a model as unsuitable for coding — the app tags
it "not for coding" in the list. `defaults.args` applies to every model and a
model's own `args` come after, so a repeated flag in a model block wins. `//`
comment lines are supported.

## What it does

- Lists the configured models, marks the loaded one, and tags models with
  `"agentic": false` as "not for coding".
- Select a model, then press **Start** to stop the current server (SIGTERM, then
  SIGKILL if needed), wait for the port to free, and launch `llama-server` with
  the same argv the Python tool builds (`-hf` or `-m`, optional `--mmproj`,
  `defaults.args` first, model `args` second, `--alias`, `--host`, `--port`).
  Selecting another model and pressing Start swaps the running model.
- **Stop server** is always available and stops whichever server is recorded in
  the shared state files — including one started by the original Python app.
- Resolves `~` and globs, insists on exactly one match for `path`/`mmproj`.
- Polls `/health` until ready (up to `startup_timeout`, 900s by default), then
  reads `/v1/models`; streams progress to the UI and sends macOS notifications.
- Asks for confirmation before reloading the model that is already serving.
- Detects a stale PID or a recycled PID belonging to a non-`llama-server`
  process and cleans up state.
- Menu-bar icon: left-click opens/focuses the window; right-click menu has
  **Open Switcher**, **Stop server**, and **Quit**. The Dock window stays.

## Look and interaction

An Atari ST / GEM interpretation using the tokens from `atari-st.md`: green
stippled desktop, single outlined white window, hatched title bar, Courier New /
monospace, and red text for alerts. There is no fake menu strip or decorative
footer — the square in the title bar hides the window to the menu bar, and the
window has no native decorations.

## Stack

- Tauri 2.13.x, Rust 1.97, WKWebView (no bundled browser runtime).
- Rust modules: `config` (parsing, globs, argv), `state` (PID/current files),
  `server` (process control, health checks), `commands` (IPC), `lib` (tray).
- Frontend is a thin vanilla TS/HTML view; all switcher logic is Rust.
- `tauri-plugin-notification` and `tauri-plugin-dialog` provide native
  notifications and dialogs — no AppleScript/System Events permission prompt.

## Versioning

`package.json` is the single source of truth. **Every `npm run build:release`
auto-increments the patch version** (`scripts/bump-version.mjs`) and writes it to
`package.json`, `package-lock.json`, `Cargo.toml`, and `tauri.conf.json` via
`scripts/sync-version.mjs`. So release 0.1.0 → 0.1.1 → 0.1.2, each in its own
`releases/v<version>/` directory with a `manifest.json` containing build time and
SHA-256 hashes. Only the live release stays at the top level of `releases/`;
older ones are moved to `releases/archive/` by the same script. No build can
ship an unsynced version, and the app displays its version in the footer. Plain
`npm run tauri build` keeps the current version for local development;
`npm run version:minor|major` is available for deliberate larger bumps.

## Verify

```bash
npm test                 # Rust unit + integration tests, serial
tests/real-model.sh      # real llama.cpp lifecycle, no downloads
```

The suite covers: version consistency; exact argv parity with the Python
switcher (hf, local path, globbed mmproj, quoted args, alias overrides); a fake
`llama-server` full lifecycle with real HTTP chat completions; and a real-model
lifecycle — launch model A and chat, stop, launch B and chat, switch straight to
C and chat, stop — with `status` checked at each step. See `tests/README.md`.

## Notes

- `startup_timeout` is 900s because a first-time `-hf` pull downloads the model.
  If a load looks stuck, watch the status strip and notifications for progress.
- Host defaults to `127.0.0.1` (loopback only), not `0.0.0.0`.
- State (PID, current model) lives in `~/.local/state/llm-switch/`.
- Local builds are ad-hoc signed. Distribution would need a Developer ID and
  notarization (out of scope).
- The original `llm` CLI remains untouched; this app is additive.
