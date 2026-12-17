#!/usr/bin/env bash
# Real llama.cpp lifecycle test: launch -> chat -> stop -> launch -> chat ->
# switch to a third model -> chat -> stop, using the actual Rust switcher core.
# No downloads: all three entries point at one already-cached local GGUF.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="$ROOT/src-tauri/target/debug/llmctl"
MODEL="${LLM_SWITCHER_MODEL_PATH:-$HOME/.cache/huggingface/hub/models--ornith-ai--Ornith-1.5-35B-A3B-GGUF/snapshots/fbbaed45c2f0e200276ffa51701a24d45dc7f57e/Ornith-1.5-35B-Q4_K_M.gguf}"
PORT="${LLM_SWITCHER_TEST_PORT:-18080}"
LLAMA_DIR="${LLM_SWITCH_LLAMA_DIR:-$HOME/Downloads/hugginfac/llama.cpp}"
ARGS="${LLM_SWITCHER_TEST_ARGS:--c 256 -t 8 -ngl 0 --jinja --temp 0}"
TMP="$(mktemp -d)"

cleanup() {
  "$BIN" stop >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap cleanup EXIT

command -v "$BIN" >/dev/null || { echo "build llmctl first: cd src-tauri && cargo build --bin llmctl" >&2; exit 1; }
[[ -f "$MODEL" ]] || { echo "no model at $MODEL" >&2; exit 1; }
[[ -x "$LLAMA_DIR/build/bin/llama-server" ]] || { echo "no llama-server in $LLAMA_DIR" >&2; exit 1; }

cat > "$TMP/models.json" <<EOF
{
  "defaults": {
    "llama_cpp_dir": "$LLAMA_DIR",
    "alias": "local-model",
    "host": "127.0.0.1",
    "port": $PORT,
    "startup_timeout": 600,
    "args": "$ARGS"
  },
  "models": [
    {"name": "test-a", "path": "$MODEL"},
    {"name": "test-b", "path": "$MODEL"},
    {"name": "test-c", "path": "$MODEL"}
  ]
}
EOF

export LLM_SWITCH_CONFIG="$TMP/models.json"
export LLM_SWITCH_STATE="$TMP/state"
export LLM_SWITCH_LLAMA_DIR="$LLAMA_DIR"

chat() {
  local label="$1" prompt="$2" out="$TMP/chat.json" content
  curl -sS --max-time 180 \
    -H 'Content-Type: application/json' \
    -d "{\"model\":\"local-model\",\"messages\":[{\"role\":\"user\",\"content\":\"$prompt\"}],\"max_tokens\":128,\"temperature\":0}" \
    "http://127.0.0.1:$PORT/v1/chat/completions" > "$out"
  content="$(python3 -c '
import json, sys
d = json.load(open(sys.argv[1]))
c = d["choices"][0]["message"]["content"]
assert isinstance(c, str) and c.strip(), "empty assistant reply"
print(c.strip().replace("\n", " ")[:160])
' "$out")"
  printf '  %s reply: %s\n' "$label" "$content"
}

expect_loaded() {
  local name="$1" status
  status="$("$BIN" status)"
  python3 -c '
import json, sys
d = json.loads(sys.argv[1])
assert d and d["name"] == sys.argv[2] and d["ready"] is True, d
assert "local-model" in d["ids"], d
' "$status" "$name"
}

expect_stopped() {
  local status
  status="$("$BIN" status)"
  [[ "$status" == "null" ]] || { echo "expected no server, got $status" >&2; exit 1; }
}

echo "Version: $("$BIN" version)"
echo "Model:   $MODEL"
echo "Port:    $PORT"

echo "1/7 clean start"
"$BIN" stop >/dev/null
expect_stopped

echo "2/7 launch test-a and chat"
"$BIN" switch test-a
expect_loaded test-a
chat test-a "Reply with the single word: ALPHA"

echo "3/7 stop test-a"
"$BIN" stop >/dev/null
expect_stopped

echo "4/7 launch test-b and chat"
"$BIN" switch test-b
expect_loaded test-b
chat test-b "Reply with the single word: BRAVO"

echo "5/7 switch directly to test-c and chat"
"$BIN" switch test-c
expect_loaded test-c
chat test-c "Reply with the single word: CHARLIE"

echo "6/7 final stop"
"$BIN" stop >/dev/null
expect_stopped

echo "7/7 versioned release check"
node "$ROOT/scripts/sync-version.mjs" >/dev/null
echo "PASS: full real-model lifecycle"
