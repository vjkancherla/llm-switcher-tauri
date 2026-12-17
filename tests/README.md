# Test suite

Run everything:

```bash
npm test                       # Rust unit + integration tests, serial
tests/real-model.sh            # real llama.cpp lifecycle (no downloads)
```

## What is covered

`npm test` (`cd src-tauri && cargo test --all-targets -- --test-threads=1`):

- `version_files_agree` — `package.json`, `Cargo.toml`, and `tauri.conf.json`
  carry the same version.
- `release_bump_auto_increments_patch` — dry-runs `bump-version.mjs` and checks
  it advances the patch number while leaving major/minor alone.
- `argv_parity_with_python_switcher` — imports the sibling `local-llm-switcher/llm`
  **read-only** and compares the exact `llama-server` argv Rust and Python build
  for `hf`, local path, globbed `mmproj`, quoted args, and alias overrides.
- `fake_server_full_lifecycle` — launch model A and get an HTTP chat completion
  back, stop it, confirm the port is free, launch model B, chat, switch directly
  to model C, chat, stop.
- `server::tests::launches_detects_health_and_stops` and the config tests.

`tests/real-model.sh` does the same lifecycle against the real `llama-server`
with a cached local GGUF, and additionally checks `llmctl status` (name, ready,
served id) after each step. It uses port 18080 and a private state directory,
so it does not touch a server another session is running. Set
`LLM_SWITCHER_MODEL_PATH`, `LLM_SWITCHER_TEST_PORT`, `LLM_SWITCH_LLAMA_DIR`, or
`LLM_SWITCHER_TEST_ARGS` to override defaults.

`llmctl` is a headless harness (`src-tauri/src/bin/llmctl.rs`), not part of the
bundled app. Build it with `cd src-tauri && cargo build --bin llmctl`.

## Versioning

`package.json` is the single source of truth. `prebuild` and `pretauri` run
`scripts/sync-version.mjs`, which writes the version into `Cargo.toml` and
`tauri.conf.json`. `npm run build:release` auto-increments the patch version, then builds and
copies the `.app`, `.dmg`, and a `manifest.json` with SHA-256 hashes into
`releases/v<version>/`. `npm run version:minor|major` is for deliberate larger
bumps. The app displays its version in the footer via the `app_version` IPC
command.
