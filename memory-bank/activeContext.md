# Active Context

Updated: 2026-12-17
Head: feature/tauri-app (local, ahead of origin; no PR)

## Next Action
none — repo pushed; all queued work complete.

## Verified State
- `/Applications/LLM Switcher.app` → 0.1.6, launched by `open -a` → 2026-12-17
- `npm test` → 0 → 2026-12-17
- `npm run build:release` → 0 → 2026-12-17 (v0.1.6)
- `releases/` top level: `archive/` + `v0.1.6/` only; v0.1.0–v0.1.5 in `releases/archive/`
- Live endpoint `http://127.0.0.1:8050/v1/models` → id `local-model` → 2026-12-17
- Public repo `vjkancherla/llm-switcher-tauri` pushed at 7389e7a → 2026-12-17

## Unverified / Assumed
- New LLM icon and monochrome tray template not yet seen on screen by the user.
- Dark-mode menu-bar tint simulated in review, not observed live.

## Blockers
- none

## Verbatim Corrections
- "let's not touch this repository" — original local-llm-switcher stays untouched; "reimplement everything in Rust, please" — no delegation to the Python `llm` script.
- "a dock window and a menu bar icon as well".
- "versioned always" + "auto-incremented for every release".
- "remove any unnecessary headers or menu bars. only keep what we need."
- "if one is loaded and if I click another and click on start it would then swap the models"; "there should also be a stop server to stop any existing server".
- "canvas is way bigger than the actual context"; "random stuff highlighted has no use"; "why is stop server highlighted when nothing is running".
- "keep the deliberate thin frame" + "dynamic label that you're recommending"; "checkbox looking icon used to minimize the app looks super odd and very non-intuitive" — minus glyph approved.
- "under the releases, I want to archive all previous releases. Only the live release should be non-archived."
- "No, this is too fancy. How about something with just a single letter? Like S or LLM" — illustrations dropped.
- "Yeah, let's go with this option" — chose B: LLM on navy.
- App rename cancelled 2026-12-17: user chose "Keep LLM Switcher".

## Watch out
- No agent-side downloads or network diagnostics on this connection; the user's link jams. All queued tasks are done; do not start new work uninvited.
- Shared config sets port `8050`; code default `8080` is only a fallback. Client snippets use 8050.
- Archiving is automatic in `scripts/build.mjs`: every build moves older `v*` dirs to `releases/archive/`.
