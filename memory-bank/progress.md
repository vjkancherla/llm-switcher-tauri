# Progress

Updated: 2026-12-17
Head: feature/tauri-app (local, ahead of origin; no PR)

## Working
- v0.1.6 is the live release: `releases/v0.1.6/` (`.app`, `.dmg`, manifest). Nothing committed.
- Icon: green LLM on navy rounded square; monochrome LLM tray template wired via `icon_templated` with `image-png` feature.

## Done (verified)
- Icon review in `.lavish/icon-directions.html` completed; user rejected illustrations, chose B (LLM on navy).
- `icon-source.png` regenerated, `npx tauri icon` populated all sizes, `tray-template.png` added.
- `scripts/build.mjs` auto-archives older `v*` releases into `releases/archive/` after each build.
- v0.1.6 built; `releases/` top level is now only `archive/` + `v0.1.6/`.
- `npm test` green; version files agree at 0.1.6.
- v0.1.6 installed to `/Applications/LLM Switcher.app`, registered with Launch Services, launches by name and path.
- Public GitHub repo `vjkancherla/llm-switcher-tauri` created; initial commit 7389e7a pushed to `feature/tauri-app` (also the remote default branch).
- README expanded to mirror the original tool: Install, Configure, OpenCode, Cline, Use, Adding a model — all adapted to the Tauri UI, no `llm` CLI commands.

## Broken (confirmed by execution)
- none

## Corrected but unconfirmed
- New icon and tray template not yet seen on screen by the user; dark-mode tint simulated only.

## Suspected
- none

## Blocked
- none

## Learnings
- `tauri::image::Image::from_bytes` needs the `image-png` feature; `icon_as_template` is deprecated in tauri 2.13 — use `icon_templated`.
- Swift + `NSBitmapImageRep` renders clean PNG icons locally without PIL/ImageMagick or network.
- User found illustrative icon directions "too fancy" — prefers a single letter.
- App rename task cancelled: user chose "Keep LLM Switcher".
- Client setup must use port 8050 from the shared config, not the code fallback 8080; verified live via /v1/models.

## Next Step
none — repo pushed; all queued work complete.
