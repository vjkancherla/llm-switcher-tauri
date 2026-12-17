# Product Context

Updated: 2026-12-17

## Problem
The current launcher is an Automator app whose whole script is `$HOME/.local/bin/llm pick`. It depends on AppleScript/System Events, asks for automation permission on first run, and quits as soon as the script ends. There is no native UI to look at.

## Desired behaviour
- One click from Dock or menu bar; a real window lists every configured model.
- Loaded model marked; non-agentic models tagged.
- Switching shows progress and ends with a macOS notification.
- Reloading the already-loaded model asks first.
- Stop server available from the window and the menu bar.
- Same notification wording and errors as `llm pick`, minus the AppleScript permission prompt.

## User-facing contract (unchanged)
- OpenCode/Cline use `http://127.0.0.1:8080/v1` with model id `local-model`.
- Config stays at `~/.config/llm-switch/models.json`; state at `~/.local/state/llm-switch/`.

## Decisions made this session
- Reimplement in Rust rather than delegate to `llm`.
- Keep both a Dock window and a menu-bar icon.
- Leave the original repo and its Automator app running untouched.
