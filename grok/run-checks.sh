#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/.."
OUT=grok/check-output.txt
: >"$OUT"
run() {
  echo "=== $* ===" | tee -a "$OUT"
  set +e
  "$@" >>"$OUT" 2>&1
  local ec=$?
  set -e
  echo "exit: $ec" | tee -a "$OUT"
  echo | tee -a "$OUT"
  return 0
}
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
run cargo build -p solidcraft
run cargo test -p solidcraft-doc --lib
run cargo test -p solidcraft-sketch --lib
run cargo check --tests -p solidcraft-engine
run cargo clippy -p solidcraft-doc -p solidcraft-engine -p solidcraft-ui-egui --all-targets -- -D warnings
run cargo xtask lists
run cargo test -p solidcraft-ui-egui --lib -- --test-threads=2