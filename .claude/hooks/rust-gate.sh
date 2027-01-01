#!/usr/bin/env bash
# Stop hook: before Claude finishes a turn, format, clippy and the unit tests
# must pass. `check.sh` does the work, and skips what has passed already for
# the files as they are. Exit 2 sends a failure back to Claude.
#
# - If Claude already got blocked once this stop (stop_hook_active), it is
#   let through with a visible warning instead, to avoid an endless loop.
# - A run that is cut off, or that never got its turn, says so: it is no pass.

input=$(cat)
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0

say() { printf '{"systemMessage": "%s"}\n' "$1"; }

out=$(timeout 540 bash ./check.sh gate 2>&1)
case $? in
0) exit 0 ;;
3) say "Rust gate: nothing was checked, since another check is running."; exit 0 ;;
124) say "Rust gate: cut off after 9 minutes, so the code is not checked."; exit 0 ;;
esac

if printf '%s' "$input" | grep -q '"stop_hook_active"[[:space:]]*:[[:space:]]*true'; then
  say "Rust gate still failing (fmt/clippy/unit tests). Claude was blocked once already, so it was allowed to stop; check its last message."
  exit 0
fi
{
  echo "Rust gate failed. Fix these before finishing (or, if you can't, explain why to the user):"
  echo
  printf '%s\n' "$out"
} >&2
exit 2
