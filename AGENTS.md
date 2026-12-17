# Project Rules

## State system
`memory-bank/` is the single state system for this repo. Do not add a build plan, tracker, or a second state system. Session start reads `memory-bank/activeContext.md`, `memory-bank/progress.md`, and `git log --oneline -15`.

## Guardrails
- All switcher logic lives in Rust; the webview stays a thin view layer.
- Do not call, embed, or reintroduce the `llm` Python script from the sibling repo.
- Do not edit `/Users/vkancherla/Downloads/Devops-Projects/local-llm-switcher/` — it is a separate live project with its own in-progress work.
- `~/.config/llm-switch/` and `~/.local/state/llm-switch/` are shared with the original tool; edit only on explicit request.
- `graphify-out/` is generated; keep it gitignored.
