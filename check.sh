#!/usr/bin/env bash
# Checks what has changed since it was last checked (docs/TESTING.md).
#
#   ./check.sh           while working, once an item is finished: a few seeds
#   ./check.sh merge     before a merge: every seed, with new records
#   ./check.sh accept    takes the golden digests as they now come out
#   ./check.sh gate      what the Stop hook runs: no tests over families
#   ./check.sh books     builds the PDF of every golden seed, which needs TeX
#
# Every step has a fingerprint of the files that it depends on. One that
# passed is not run again until they change.

set -u
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")" || exit 1
level="${1:-work}"
case "$level" in work | merge | accept | gate | books) ;; *)
  sed -n '2,9s/^# \{0,1\}//p' "$0"
  exit 1
  ;;
esac

passed=target/check
mkdir -p "$passed"
log="$passed/log"

# One build at a time, over all worktrees: several at once take each far more
# than its share longer. The gate does not wait long.
lock="$(git rev-parse --path-format=absolute --git-common-dir)/check.lock"
patience=1800
[ "$level" = gate ] && patience=60
waited=0
until mkdir "$lock" 2>/dev/null; do
  # A run that was killed leaves its lock.
  owner=$(cat "$lock/pid" 2>/dev/null)
  if [ -n "$owner" ] && ! kill -0 "$owner" 2>/dev/null; then
    rm -rf "$lock"
    continue
  fi
  [ $waited = 0 ] && echo "waiting for another check (process ${owner:-unknown})"
  if [ $waited -ge $patience ]; then
    echo "NOT CHECKED: another check has run for ${patience}s ($lock)"
    exit 3
  fi
  sleep 2
  waited=$((waited + 2))
done
echo $$ >"$lock/pid"
trap 'rm -rf "$lock"' EXIT
trap 'exit 130' INT TERM

# A hash of the names and contents of the files under some paths.
fingerprint() {
  local files
  files=$(git ls-files --cached --others --exclude-standard -- "$@" | sort -u |
    while IFS= read -r f; do [ -f "$f" ] && printf '%s\n' "$f"; done)
  {
    printf '%s\n' "$files"
    printf '%s\n' "$files" | git hash-object --stdin-paths
  } | git hash-object --stdin
}

cargo=(Cargo.toml Cargo.lock rust-toolchain.toml clippy.toml engine/Cargo.toml publisher/Cargo.toml)
# What a record depends on, what the engine's tests read, and the publisher's.
makes=("${cargo[@]}" engine/src data)
engine=("${makes[@]}" engine/tests schema viewer)
publisher=("${makes[@]}" engine/tests/support publisher)
units=("${makes[@]}" engine/proptest-regressions)

fail=0
# If the golden digests are as they were, so is the output, whatever became of
# the sources: then a step that looks at the output has passed too. This is a
# hash of the digests and of the tests, once it is known that they still hold.
output=
# step NAME [PATH...] -- COMMAND...: runs the command unless it has passed for
# the files as they are, and says in a line how it went.
step() {
  local name="$1" paths=() now start status
  shift
  while [ "$1" != -- ]; do
    paths+=("$1")
    shift
  done
  shift
  now=$(fingerprint "${paths[@]}")
  if grep -qxF "$now" "$passed/$name" 2>/dev/null; then
    echo "  same    $name"
    return
  fi
  if [ -n "$output" ] && grep -qxF "$output" "$passed/$name" 2>/dev/null; then
    echo "  same    $name (the output has not changed)"
    return
  fi
  start=$SECONDS
  "$@" >"$log" 2>&1
  status=$?
  if [ $status = 0 ]; then
    printf '%s\n' "$now" $output >"$passed/$name"
    echo "  ok      $name ($((SECONDS - start))s)"
  else
    fail=1
    echo "  FAILED  $name ($((SECONDS - start))s)"
    if [ "$name" = golden ] && grep -q 'Snapshot Summary' "$log"; then
      # The parts of the output that differ.
      grep -E '^ *[0-9]* *[0-9]* *│[-+]' "$log" | sed 's/^[^│]*│//' | head -n 40
      echo "  ($(grep -cE '│\+' "$log") lines are new)"
    elif grep -q '^failures:' "$log"; then
      # What the tests that failed said.
      sed -n '/^failures:/,/^failures:/p' "$log" | grep -v '^[[:space:]]*$' | head -n 60
    else
      grep -v '^[[:space:]]*$' "$log" | head -n 60
    fi
  fi
  return $status
}
# What has passed with every seed has passed with a few.
also() { [ -f "$passed/$1" ] && cp "$passed/$1" "$passed/$2"; }

tests=(cargo test --release --workspace)

# What the PDFs depend on. They are built and their logs read by an example of
# the publisher, since no test needs TeX.
printed=("${makes[@]}" publisher/src publisher/templates publisher/examples golden/seeds.txt)
if [ "$level" = books ]; then
  step books "${printed[@]}" -- cargo run --release --quiet -p conlang-publisher --example books
  exit $?
fi

units_publisher() {
  local built program
  built=$("${tests[@]}" --lib --no-run 2>&1)
  program=$(printf '%s\n' "$built" | tr '\\' / | sed -n 's/.*(\(.*conlang_publisher-[^)]*\)).*/\1/p')
  if [ -z "$program" ]; then
    printf '%s\n' "$built"
    return 1
  fi
  (cd publisher && "../$program" --quiet)
}

# The records are kept for each state of the engine, and only for the last.
# They are large, 10 MB each.
records() {
  local root="$PWD/target/records" now
  command -v cygpath >/dev/null && root=$(cygpath -m "$root")
  now=$(fingerprint "${makes[@]}")
  mkdir -p target/records
  for old in target/records/*; do
    [ "$old" = "target/records/$now" ] || rm -rf "$old"
  done
  export RECORDS="$root/$now"
}

step fmt "${cargo[@]}" '*.rs' -- cargo fmt --all --check
[ "$level" = accept ] ||
  step clippy "${cargo[@]}" '*.rs' publisher/templates -- \
    cargo clippy --workspace --all-targets --quiet -- -D warnings ||
  # What does not compile cannot be tested.
  ! grep -q 'error\[E' "$log" || exit 1

[ "$level" = accept ] ||
  {
    # Both crates' are built together, or cargo would compile the engine for
    # each. If the engine is as it was, only the publisher's are run.
    step units "${units[@]}" -- "${tests[@]}" --lib --quiet
    step units-publisher "${units[@]}" publisher/src publisher/templates -- units_publisher
  }

[ "$level" = gate ] && exit $fail
records

golden() {
  # The step that compares the digests writes the whole output beside them.
  step golden "${engine[@]}" "${publisher[@]}" golden -- "${tests[@]}" --no-fail-fast --tests -- golden_
}

case "$level" in
accept)
  INSTA_UPDATE=always golden
  git --no-pager diff --stat -- golden
  ;;
work)
  if golden; then
    # Replaying a log and the polish pass leave no trace in the output.
    output=$(fingerprint golden engine/tests publisher/tests schema viewer \
      engine/src/history/replay.rs engine/src/history/state publisher/src/polish)
  else
    echo "  If the change is meant: read target/golden (golden/README.md), then ./check.sh accept"
  fi
  export CHECK_SEEDS=16
  step families "${engine[@]}" -- "${tests[@]}" --test families -- --skip golden_
  step pamphlets "${publisher[@]}" -- "${tests[@]}" --test pamphlets -- --skip golden_
  ;;
merge)
  # The engine's tests make every record anew, and the publisher's read them.
  export RECORDS_FRESH=1
  # Long replays are for changes of how languages change.
  base=$(git merge-base HEAD master)
  if ! git diff --quiet "$base" -- engine/src/history engine/src/phonology data; then
    export REPLAY_SEEDS=300
  fi
  step families-all "${engine[@]}" -- "${tests[@]}" --test families -- --skip golden_ && also families-all families
  unset RECORDS_FRESH
  golden
  step pamphlets-all "${publisher[@]}" -- "${tests[@]}" --test pamphlets -- --skip golden_ && also pamphlets-all pamphlets
  grep -qxF "$(fingerprint "${printed[@]}")" "$passed/books" 2>/dev/null ||
    echo "  The books have not been built as they are now: ./check.sh books"
  ;;
esac
exit $fail
