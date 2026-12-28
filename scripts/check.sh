#!/usr/bin/env bash
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
# fmt + clippy + tests + examples + licence headers. Prints summaries only; details go to /tmp.
set -o pipefail
cd "$(dirname "$0")/.."

cargo fmt --all --check >/tmp/plantgate-fmt.log 2>&1 \
  || { head -20 /tmp/plantgate-fmt.log; echo "fmt: run cargo fmt --all"; exit 1; }

cargo clippy --workspace --all-targets --quiet -- -D warnings >/tmp/plantgate-clippy.log 2>&1 \
  || { grep -A10 -E "^(error|warning)" /tmp/plantgate-clippy.log | head -40; echo "clippy: failed"; exit 1; }

cargo test --workspace --quiet >/tmp/plantgate-test.log 2>&1; t=$?
grep -aE "^test result" /tmp/plantgate-test.log \
  | awk '{p+=$4; f+=$6} END {printf "tests: %d passed, %d failed\n", p, f}'
[ $t -ne 0 ] && { grep -a -B2 -A12 -E "FAILED|panicked|^error" /tmp/plantgate-test.log | head -40; exit 1; }

# every example is clean and the README table matches it
python3 scripts/readme-numbers.py --check || exit 1

# licence headers (CLAUDE.md "Licence header", D-004)
missing=$(git ls-files '*.rs' '*.sh' '*.py' '*.ts' '*.tsx' '*.mjs' 2>/dev/null \
  | while read -r f; do
      head -4 "$f" | grep -q "Copyright (C) 2026 Mustafa Keceli. All rights reserved." || echo "$f"
    done)
if [ -n "$missing" ]; then
  echo "licence header missing in:"; echo "$missing" | head -10; exit 1
fi

echo "check: ok"
