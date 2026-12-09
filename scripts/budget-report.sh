#!/usr/bin/env bash
# Runs the Wasm budget tests and prints a Markdown report of CPU, memory,
# read entries and Wasm size against the budgets in
# contracts/registry/src/test/wasm.rs (documented in docs/resources.md).
#
#   ./scripts/budget-report.sh            report to stdout
#   ./scripts/budget-report.sh out.md     also write it to out.md
#
# Needs the built Wasm (`stellar contract build`). Exits non-zero if a budget
# test fails, after printing the report, so CI shows which call went over.

# shellcheck source=scripts/common.sh
source "$(dirname "$0")/common.sh"

[[ -f "$WASM" ]] || die "$WASM not found; run 'stellar contract build' first"

log="$(mktemp)"
trap 'rm -f "$log"' EXIT

status=0
(cd "$ROOT" && DOME_REGISTRY_WASM="$WASM" cargo test -q -p dome-registry --lib test::wasm -- --nocapture --test-threads=1) >"$log" 2>&1 || status=$?

if ! grep -q '^budget-report|' "$log"; then
  cat "$log" >&2
  die "the budget tests printed no measurements"
fi

pct() { awk -v a="$1" -v b="$2" 'BEGIN { printf "%.0f%%", 100 * a / b }'; }
mark() { [[ "$1" -le "$2" ]] && echo "✅" || echo "❌"; }

report() {
  echo "<!-- dome-budget-report -->"
  echo "### Resource budgets"
  echo
  echo "Measured on the built Wasm with soroban-sdk testutils. Budgets: \`contracts/registry/src/test/wasm.rs\`, explained in \`docs/resources.md\`."
  echo
  local size limit
  IFS='|' read -r _ _ size limit < <(grep '^budget-report|wasm_size|' "$log")
  echo "**Wasm size:** $size / $limit bytes ($(pct "$size" "$limit")) $(mark "$size" "$limit")"
  echo
  echo "| Call | CPU instructions | Budget | Used | Memory (bytes) | Budget | Used | Read entries | Budget | |"
  echo "|---|---:|---:|---:|---:|---:|---:|---:|---:|---|"
  local name cpu cpu_b mem mem_b reads reads_b ok
  while IFS='|' read -r _ _ name cpu cpu_b mem mem_b reads reads_b; do
    ok="✅"
    if [[ "$cpu" -gt "$cpu_b" || "$mem" -gt "$mem_b" || "$reads" -gt "$reads_b" ]]; then ok="❌"; fi
    echo "| \`$name\` | $cpu | $cpu_b | $(pct "$cpu" "$cpu_b") | $mem | $mem_b | $(pct "$mem" "$mem_b") | $reads | $reads_b | $ok |"
  done < <(grep '^budget-report|call|' "$log")
  if [[ "$status" -ne 0 ]]; then
    echo
    echo "**The budget tests failed.** Make the change cheaper, or raise the budget in both \`test/wasm.rs\` and \`docs/resources.md\` with the reason in the PR."
  fi
}

if [[ -n "${1:-}" ]]; then
  report | tee "$1"
else
  report
fi

if [[ "$status" -ne 0 ]]; then
  grep -E 'panicked|budget' "$log" | grep -v '^budget-report|' >&2 || true
  exit "$status"
fi
