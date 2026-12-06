#!/usr/bin/env bash
set -euo pipefail

action_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
fixture="$(mktemp -d)"
trap 'rm -rf "$fixture"' EXIT
repo="$fixture/repo"

git init -q "$repo"
git -C "$repo" config user.name "Release Arcana Test"
git -C "$repo" config user.email "test@example.invalid"
mkdir -p "$repo/db"
git -C "$repo" commit -q --allow-empty -m "Base"
base="$(git -C "$repo" rev-parse HEAD)"
printf '%s\n' 'ALTER TABLE accounts ADD COLUMN display_name text;' > "$repo/db/001.sql"
git -C "$repo" add .
git -C "$repo" commit -qm "Add display name"
clean="$(git -C "$repo" rev-parse HEAD)"
printf '%s\n' 'ALTER TABLE accounts DROP COLUMN nickname;' > "$repo/db/002.sql"
git -C "$repo" add .
git -C "$repo" commit -qm "Drop nickname"
risk="$(git -C "$repo" rev-parse HEAD)"

run_action() {
  local expected="$1" base_ref="$2" head_ref="$3" gate="$4" status=0
  : > "$fixture/summary"
  : > "$fixture/output"
  GITHUB_ACTION_PATH="$action_dir" GITHUB_WORKSPACE="$repo" \
    GITHUB_STEP_SUMMARY="$fixture/summary" GITHUB_OUTPUT="$fixture/output" \
    ARCANA_BASE="$base_ref" ARCANA_HEAD="$head_ref" ARCANA_CI=pass ARCANA_GATE="$gate" \
    bash "$action_dir/scripts/run.sh" > "$fixture/log" 2>&1 || status=$?

  if [[ "$status" != "$expected" ]]; then
    cat "$fixture/log" >&2
    printf 'Expected exit %s, got %s\n' "$expected" "$status" >&2
    return 1
  fi
}

run_action 0 "$clean" "$risk" false
grep -q '^## The Build$' "$fixture/summary"
grep -q '^## Tower of Migrations$' "$fixture/summary"
grep -q 'db/002.sql:1: DROP COLUMN' "$fixture/summary"
grep -q '^## Wheel of Rollback$' "$fixture/summary"
grep -q '^risk-detected=true$' "$fixture/output"
grep -q '^::warning' "$fixture/log"

run_action 1 "$clean" "$risk" true
grep -q 'db/002.sql:1: DROP COLUMN' "$fixture/summary"
grep -q '^risk-detected=true$' "$fixture/output"

run_action 0 "$base" "$clean" true
grep -q 'No matching migration risks' "$fixture/summary"
grep -q '^risk-detected=false$' "$fixture/output"

run_action 2 bad-ref "$risk" false
grep -q 'Could not resolve base revision' "$fixture/log"
test ! -s "$fixture/summary"
printf 'Action integration tests passed\n'
