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
  reads `/v1/models`; streams progress to the UI and sends macOS notifications
  ("Loading…", "Ready in Ns – serving …").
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

## Build and install

```bash
npm install
npm run build:release
open "releases/v$(node -p 'require("./package.json").version')/LLM Switcher.app"
```

Or copy that `.app` to `/Applications` and drag it to the Dock.

Development: `npm run tauri dev`.

## Versioning

`package.json` is the single source of truth. **Every `npm run build:release`
auto-increments the patch version** (`scripts/bump-version.mjs`) and writes it to
`package.json`, `package-lock.json`, `Cargo.toml`, and `tauri.conf.json` via
`scripts/sync-version.mjs`. So release 0.1.0 → 0.1.1 → 0.1.2, each in its own
`releases/v<version>/` directory with a `manifest.json` containing build time and
SHA-256 hashes. No build can ship an unsynced version, and the app displays its
version in the footer. Plain `npm run tauri build` keeps the current version for
local development; `npm run version:minor|major` is available for deliberate
larger bumps.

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

- Local builds are ad-hoc signed. Distribution would need a Developer ID and
  notarization (out of scope).
- The original `llm` CLI remains untouched; this app is additive.
