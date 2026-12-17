# Project Brief

Updated: 2026-12-17

## Purpose
Provide a proper native macOS app for switching the local model served by llama.cpp, replacing the Automator launcher that only runs the `llm` Python script. The original tool keeps running untouched as a second option.

## Scope
- Standalone Tauri app in its own repo beside `local-llm-switcher`.
- Reimplement all switcher behaviour in Rust; do not call or embed `llm`.
- Keep the same config/state format and env overrides so the two coexist.
- Dock window plus menu-bar icon.

## Out of scope
- Changing models.json, sampling args, or llama-server flags.
- Remote/network models, second server instance.
- Notarization, auto-updates, Linux/Windows builds.
- Any edit to the original `local-llm-switcher` repo.

## Success criteria
- App lists models, marks the loaded one, switches/stops, notifies, and confirms reload like `llm pick`.
- Both Dock window and menu-bar icon work.
- Built `.app`/`.dmg` launch from `/Applications`.
- Real model load verified once the Qwen4 download finishes elsewhere.

## Constraints
- macOS only, WKWebView via Tauri.
- Port 8080 and the `local-model` alias contract are unchanged.
