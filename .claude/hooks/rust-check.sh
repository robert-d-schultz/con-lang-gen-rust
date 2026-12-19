#!/usr/bin/env bash
# PostToolUse hook (Edit|Write): after Claude edits a .rs file, format the
# workspace and run clippy. Any errors or warnings are fed back to Claude
# (exit 2 sends stderr to the model) so they get fixed in the same pass.
# Warnings here are informational; the Stop hook is the real gate.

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

fmt_out=$(cargo fmt --all 2>&1)
if [ $? -ne 0 ]; then
  {
    echo "cargo fmt failed after editing $file (usually a syntax error):"
    printf '%s\n' "$fmt_out" | head -n 40
  } >&2
  exit 2
fi

out=$(cargo clippy --workspace --all-targets --message-format=short --quiet 2>&1)
status=$?
problems=$(printf '%s\n' "$out" | grep -E '(^|: )(error|warning)(\[[^]]*\])?:' )

if [ $status -ne 0 ] || [ -n "$problems" ]; then
  {
    echo "cargo clippy after editing $file:"
    printf '%s\n' "$out" | grep -v '^[[:space:]]*$' | head -n 60
    echo "(Errors must be fixed now. Warnings may be expected mid-change, but must be gone before you finish: the Stop gate runs clippy with -D warnings.)"
  } >&2
  exit 2
fi
exit 0
