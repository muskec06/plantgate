#!/usr/bin/env bash
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
# fmt + clippy + tests + examples + licence headers. Prints summaries only; details go to /tmp.
set -o pipefail
cd "$(dirname "$0")/.."

cargo fmt --all --check >/tmp/stationowl-fmt.log 2>&1 \
  || { head -20 /tmp/stationowl-fmt.log; echo "fmt: run cargo fmt --all"; exit 1; }

cargo clippy --workspace --all-targets --quiet -- -D warnings >/tmp/stationowl-clippy.log 2>&1 \
  || { grep -A10 -E "^(error|warning)" /tmp/stationowl-clippy.log | head -40; echo "clippy: failed"; exit 1; }

# the page: web/dist is what tsc makes of web/src
bash scripts/web.sh --check || exit 1
python3 scripts/texts.py || exit 1
bash scripts/playground.sh || exit 1

# built once, then every crate's tests at the same time; nothing is left out
rm -f /tmp/stationowl-test-*.log
cargo test --workspace --no-run --quiet >/tmp/stationowl-test-build.log 2>&1 \
  || { grep -A12 -E "^error" /tmp/stationowl-test-build.log | head -40; echo "tests: do not build"; exit 1; }
jobs=()
for crate in crates/*/; do
  crate=$(basename "$crate")
  cargo test -p "$crate" --quiet >"/tmp/stationowl-test-$crate.log" 2>&1 & jobs+=($!)
done
t=0; for job in "${jobs[@]}"; do wait "$job" || t=1; done
cat /tmp/stationowl-test-stationowl-*.log | grep -aE "^test result" \
  | awk '{p+=$4; f+=$6} END {printf "tests: %d passed, %d failed\n", p, f}'
[ $t -ne 0 ] && { grep -a -h -B2 -A12 -E "FAILED|panicked|^error" /tmp/stationowl-test-stationowl-*.log | head -40; exit 1; }

# every example is clean and the README table matches it
for example in examples/*/; do
  target/debug/stationowl review "$example" > /tmp/stationowl-review.txt || { cat /tmp/stationowl-review.txt; exit 1; }
done
for example in hydraulic-unit factory-supply; do
  target/debug/stationowl verify "examples/$example" > /tmp/stationowl-verify.txt || { cat /tmp/stationowl-verify.txt; exit 1; }
done
# these three have nothing to do with each other
jobs=()
for script in evals agent-run agent-import; do
  python3 "scripts/$script.py" --self-test >"/tmp/stationowl-self-$script.txt" 2>&1 & jobs+=($!)
done
t=0; for job in "${jobs[@]}"; do wait "$job" || t=1; done
cat /tmp/stationowl-self-{evals,agent-run,agent-import}.txt
[ $t -eq 0 ] || exit 1
python3 scripts/device-test.py >/tmp/stationowl-device.txt 2>&1 & device=$!
python3 scripts/guide-test.py; guide=$?
wait $device; device=$?
cat /tmp/stationowl-device.txt
[ $guide -eq 0 ] && [ $device -eq 0 ] || exit 1
python3 scripts/site.py || exit 1
python3 scripts/size.py --check || exit 1
python3 scripts/readme-numbers.py --check || exit 1

# licence headers (CLAUDE.md "Licence header", D-004)
missing=$(git ls-files '*.rs' '*.sh' '*.py' '*.ts' '*.tsx' '*.js' '*.css' '*.mjs' 2>/dev/null \
  | while read -r f; do
      head -4 "$f" | grep -q "Copyright (C) 2026 Mustafa Keceli. All rights reserved." || echo "$f"
    done)
if [ -n "$missing" ]; then
  echo "licence header missing in:"; echo "$missing" | head -10; exit 1
fi

echo "check: ok"
