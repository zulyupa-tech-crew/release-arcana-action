#!/usr/bin/env bash
set -euo pipefail

case "${ARCANA_GATE:-false}" in
  true|false) ;;
  *) printf 'fail-on-risk must be true or false.\n' >&2; exit 2 ;;
esac

case "${ARCANA_CI:-unknown}" in
  pass|fail|unknown) ;;
  *) printf 'ci-status must be pass, fail, or unknown.\n' >&2; exit 2 ;;
esac

if [[ -z "${ARCANA_BASE:-}" ]]; then
  printf 'Set the base input to a Git revision available in the checkout.\n' >&2
  exit 2
fi

base="$(git -C "$GITHUB_WORKSPACE" rev-parse --verify --end-of-options "${ARCANA_BASE}^{commit}" 2>/dev/null)" || {
  printf 'Could not resolve base revision. Make sure both commits are in the checkout.\n' >&2
  exit 2
}
head="$(git -C "$GITHUB_WORKSPACE" rev-parse --verify --end-of-options "${ARCANA_HEAD:-HEAD}^{commit}" 2>/dev/null)" || {
  printf 'Could not resolve head revision. Make sure both commits are in the checkout.\n' >&2
  exit 2
}

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT

git -C "$GITHUB_WORKSPACE" -c core.quotePath=false diff \
  --no-color --no-ext-diff --no-textconv --src-prefix=a/ --dst-prefix=b/ \
  "$base" "$head" -- '*.sql' > "$scratch/migrations.diff"

# Build the action's source, outside the inspected checkout.
(
  cd "$scratch"
  cargo build --manifest-path "$GITHUB_ACTION_PATH/Cargo.toml" \
    --target-dir "$scratch/target" --release --locked --offline --quiet
)

status=0
"$scratch/target/release/release-arcana" "$scratch/migrations.diff" \
  --ci "${ARCANA_CI:-unknown}" --fail-on-risk > "$scratch/report.md" || status=$?

case "$status" in
  0|1) ;;
  *) exit "$status" ;;
esac

cat "$scratch/report.md" >> "$GITHUB_STEP_SUMMARY"
if [[ "$status" == 1 ]]; then
  printf 'risk-detected=true\n' >> "$GITHUB_OUTPUT"
  if [[ "${ARCANA_GATE:-false}" == true ]]; then
    printf '::error title=Release Arcana::Migration risk or failed CI. Read the job summary.\n'
    exit 1
  fi
  printf '::warning title=Release Arcana::Migration risk or failed CI. Read the job summary.\n'
else
  printf 'risk-detected=false\n' >> "$GITHUB_OUTPUT"
fi
