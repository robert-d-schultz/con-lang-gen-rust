#!/usr/bin/env bash
# Stop hook: before Claude finishes a turn, require
#   cargo fmt --check, cargo clippy -D warnings, the unit tests
# to pass. Exit 2 sends the failure back to Claude, which keeps working.
#
# - The tests over whole families and the golden digests are not run here:
#   Claude runs those that fit the change (docs/TESTING.md, "What to run").
# - The tests are built with --release, as those are, so nothing is built twice.
# - Skips turns after which the files are as they were at the last pass. Only
#   their content counts, so a commit does not start it again.
# - If Claude already got blocked once this stop (stop_hook_active), it is
#   let through with a visible warning instead, to avoid an endless loop.

export PATH="$HOME/.cargo/bin:$PATH"

input=$(cat)
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0

stamp_dir=".claude/.cache"
stamp="$stamp_dir/rust-gate-pass"
mkdir -p "$stamp_dir"

# The names and contents of the files that the checks depend on.
files=$(git ls-files --cached --others --exclude-standard -- \
  '*.rs' '*.toml' '*.snap' 'Cargo.lock' 'data' 'publisher' \
  'engine/proptest-regressions' 2>/dev/null \
  | sort -u | while IFS= read -r f; do [ -f "$f" ] && printf '%s\n' "$f"; done)
fingerprint=$( {
  printf '%s\n' "$files"
  printf '%s\n' "$files" | git hash-object --stdin-paths 2>/dev/null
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
  report+="(unit tests skipped: the code does not compile)"$'\n'
else
  # The modules skipped make whole families first.
  run "unit tests" cargo test --release --workspace --lib --quiet -- \
    --skip world::tests --skip history::grammatical::tests
fi

if [ $fail -eq 0 ]; then
  [ -n "$fingerprint" ] && printf '%s' "$fingerprint" > "$stamp"
  exit 0
fi

if printf '%s' "$input" | grep -q '"stop_hook_active"[[:space:]]*:[[:space:]]*true'; then
  echo '{"systemMessage": "Rust gate still failing (fmt/clippy/unit tests). Claude was blocked once already, so it was allowed to stop; check its last message."}'
  exit 0
fi

{
  echo "Rust gate failed. Fix these before finishing (or, if you can't, explain why to the user):"
  echo
  printf '%s' "$report"
} >&2
exit 2
