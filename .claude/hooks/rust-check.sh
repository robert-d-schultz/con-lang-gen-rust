#!/usr/bin/env bash
# PostToolUse hook (Edit|Write): formats the workspace after Claude edits a
# .rs file. A file that cannot be read as Rust is fed back to Claude (exit 2).
# Clippy waits for `check.sh`: halfway through a change its errors are no news.

export PATH="$HOME/.cargo/bin:$PATH"

input=$(cat)
# Pull tool_input.file_path out of the JSON without jq, then unescape "\\".
file=$(printf '%s' "$input" \
  | sed -n 's/.*"file_path"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' \
  | head -n 1 | sed 's/\\\\/\\/g')

case "$file" in
  *.rs) ;;
  *) exit 0 ;;
esac

cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0

if ! out=$(cargo fmt --all 2>&1); then
  {
    echo "cargo fmt failed after editing $file (usually a syntax error):"
    printf '%s\n' "$out" | head -n 40
  } >&2
  exit 2
fi
exit 0
