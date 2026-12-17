# Tech Context

Updated: 2026-12-17

## Stack
- Tauri 2.13.x core/CLI, `tauri-build` 2.8.x; macOS WKWebView (no runtime shipped).
- Rust 1.97.1; targets aarch64-apple-darwin and x86_64-apple-darwin.
- Frontend: vanilla TypeScript + Vite 7, no UI framework.
- Crates: tauri (`tray-icon` feature), tauri-plugin-dialog, tauri-plugin-notification, serde, serde_json, glob, libc.

## Layout
- `src-tauri/src/config.rs` — config structs, `//` comments, ~ + glob resolution, shlex-like args, argv build.
- `src-tauri/src/state.rs` — server.pid / current.json.
- `src-tauri/src/server.rs` — alive/is_llama, port probe, raw HTTP `/health` + `/v1/models`, signals, spawn, wait loop, events.
- `src-tauri/src/commands.rs` — IPC commands including `app_version`, `hide_window`, switch mutex.
- `src-tauri/src/lib.rs` — public modules, plugins, tray/menu, invoke_handler.
- `index.html`, `src/styles.css`, `src/main.ts` — Atari ST / GEM view: green stipple, undecorated window, directory list, Start/Stop.
- `src-tauri/src/bin/llmctl.rs` — headless test harness, not bundled; `default-run = "llm-switcher"` is required by Tauri.
- `scripts/bump-version.mjs`, `scripts/sync-version.mjs`, `scripts/build.mjs` — auto-bump, sync, versioned release.
- `tests/e2e.rs`, `tests/real-model.sh`, `tests/README.md` — test suite.

## Commands
- `npm install` → 0 → 2026-12-16
- `npx tauri icon icon-source.png` → icons generated → 2026-12-16
- `npm run sync-version` → 0 → 2026-12-16
- `npm test` → 0 (7 passed) → 2026-12-17
- `npm run build:release` → 0 (auto-bump 0.1.3 → 0.1.4; releases/v0.1.4 + manifest) → 2026-12-17
- `tests/real-model.sh` → 0 → 2026-12-16
- all four version files agree on 0.1.4 → 0 → 2026-12-17
- bundle launch + quit → 0 → 2026-12-17

## Versioning
- `package.json` version is the single source of truth; `prebuild` / `pretauri` sync it into `Cargo.toml` and `tauri.conf.json`.
- `npm run build:release` runs `bump-version.mjs` first: patch auto-increments, `package-lock.json` is updated too, and output goes to a new `releases/v<version>/` with `manifest.json` (built_at, SHA-256, bytes).
- Plain `npm run tauri build` does not bump; `npm run version:minor|major` is for deliberate larger bumps.

## Artifacts
- `releases/v0.1.4/LLM Switcher.app` (current, thin frame + dynamic labels)
- `releases/v0.1.4/LLM Switcher_0.1.4_x64.dmg`
- `releases/v0.1.0/` … `v0.1.3/` (previous releases, kept)

## Dependencies
- Local llama.cpp build: `~/Downloads/hugginfac/llama.cpp`.
- Only cached full GGUF: Ornith-1.5-35B-Q4_K_M (20 GB) — no other models may be downloaded.
- Xcode Command Line Tools for macOS bundling.

## Constraints
- `startup_timeout` 900s; a first-time `-hf` pull can take that long.
- Host defaults to 127.0.0.1; alias `local-model`.
- Window is 600×300 with a deliberate 6px green frame (user's choice), `decorations: false`; title-bar square calls `hide_window`, tray icon reopens it. It is a GEM close-box motif, not a checkbox.
- No fake menus, headers, counters or footer — user asked to keep only what is needed. Stop server is muted when idle; button label is dynamic: `Start` / `Switch to <name>` / `Reload` / `Select model`.
- No agent-side downloads or network diagnostics on this connection.

## Do not touch
- `/Users/vkancherla/Downloads/Devops-Projects/local-llm-switcher/` (separate live project)
- `~/.config/llm-switch/`, `~/.local/state/llm-switch/` (shared config/state; edit only on request)
- `/Applications/SwitchAIModel.app` (existing launcher)
