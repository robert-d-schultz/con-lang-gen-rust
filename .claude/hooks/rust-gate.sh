#!/usr/bin/env bash
# Stop hook: before Claude finishes a turn, require
#   cargo fmt --check, cargo clippy -D warnings, cargo test
# to pass. Exit 2 sends the failure back to Claude, which keeps working.
#
# - Skips turns that changed nothing Rust-relevant since the last pass
#   (fingerprint of HEAD + git status of Rust/data paths), so chat-only
#   turns stay fast.
# - If Claude already got blocked once this stop (stop_hook_active), it is
#   let through with a visible warning instead, to avoid an endless loop.

export PATH="$HOME/.cargo/bin:$PATH"

input=$(cat)
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0

stamp_dir=".claude/.cache"
stamp="$stamp_dir/rust-gate-pass"
mkdir -p "$stamp_dir"

fingerprint=$( {
  git rev-parse HEAD 2>/dev/null
  git status --porcelain --untracked-files=all -- \
    '*.rs' '*.toml' 'Cargo.lock' 'data' 'golden' 'schema' 2>/dev/null
  # Include content of modified files so re-edits are noticed too.
  git diff HEAD -- '*.rs' '*.toml' 'data' 'golden' 'schema' 2>/dev/null
} | git hash-object --stdin 2>/dev/null)

if [ -n "$fingerprint" ] && [ -f "$stamp" ] && [ "$(cat "$stamp")" = "$fingerprint" ]; then
  exit 0
fi

report=""
fail=0

run() {
  local name="$1"; shift
  local out
  out=$("$@" 2>&1)
  if [ $? -ne 0 ]; then
    fail=1
    report+="### $name failed"$'\n'
    report+=$(printf '%s\n' "$out" | grep -v '^[[:space:]]*$' | tail -n 60)$'\n\n'
  fi
}

run "cargo fmt --all --check" cargo fmt --all --check
run "cargo clippy (-D warnings)" cargo clippy --workspace --all-targets --quiet -- -D warnings
# Tests can't run if the code doesn't compile; don't repeat the same errors.
# (Real compiler errors carry a code like error[E0277]; lint failures don't.)
if [[ "$report" == *"error[E"* ]]; then
  report+="(cargo test skipped: the code does not compile)"$'\n'
else
  run "cargo test" cargo test --workspace --quiet
fi

if [ $fail -eq 0 ]; then
  [ -n "$fingerprint" ] && printf '%s' "$fingerprint" > "$stamp"
  exit 0
fi

if printf '%s' "$input" | grep -q '"stop_hook_active"[[:space:]]*:[[:space:]]*true'; then
  echo '{"systemMessage": "Rust gate still failing (fmt/clippy/test). Claude was blocked once already, so it was allowed to stop; check its last message."}'
  exit 0
fi

{
  echo "Rust gate failed. Fix these before finishing (or, if you can't, explain why to the user):"
  echo
  printf '%s' "$report"
} >&2
exit 2
