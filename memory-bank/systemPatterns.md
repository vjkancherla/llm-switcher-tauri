# System Patterns

Updated: 2026-12-17

## Architecture
- Tauri Rust backend owns all behaviour; the webview is a thin renderer plus native dialog/notification calls.
- One source of truth for config/state: the same paths as the Python tool, no second copy of its logic.
- Commands are synchronous and run on Tauri's command thread pool; a `Mutex<()>` serialises switches.

## Process lifecycle
- `switch` → stop old (SIGTERM 15s → SIGKILL 5s) → wait for port (30s) → spawn detached (`process_group(0)`) with logs → write PID/current → poll `/health` every 250ms → read `/v1/models`.
- The child is reaped in a dedicated thread; its exit status doubles as early-failure detection.
- Stale/recycled PID detection via `kill(pid, 0)` plus `ps ... llama-server`.

## Event flow
- Rust emits `switch-event` (`starting` / `progress` / `ready`) to the webview.
- Tray `stop` emits `server-stopped` or `app-error`; the frontend turns these into notifications/dialogs.

## Tray
- `TrayIconBuilder` with menu Open / Stop / Quit; `show_menu_on_left_click(false)`. Left-click shows and focuses the main window; the Dock icon stays.

## IPC shape
- `list_models()` → `{models:[{name,source,agentic,loaded}], current, host, port}`
- `status()` → object or null
- `switch_model(name)` → `{name, seconds, ids, alias, url}`
- `stop_server()` → `{stopped:true}`

## Decisions
- Session decisions are recorded in `progress.md` until promoted to ADRs in `docs/decisions/`.
