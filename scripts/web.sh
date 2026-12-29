#!/usr/bin/env bash
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
# Compiles web/src to web/dist (D-044). --check changes nothing and fails when dist is out of date.
set -o pipefail
cd "$(dirname "$0")/../web"
command -v npm >/dev/null 2>&1 || { echo "web: Node is needed to compile the page"; exit 1; }
# again when the lock file is newer than what is installed
if [ ! -f node_modules/.package-lock.json ] || [ package-lock.json -nt node_modules/.package-lock.json ]; then
  npm ci --no-audit --no-fund --silent >/tmp/stationowl-npm.log 2>&1 \
    || { tail -5 /tmp/stationowl-npm.log; echo "web: npm ci failed"; exit 1; }
  touch node_modules/.package-lock.json
fi
out=dist
[ "$1" = "--check" ] && { out=$(mktemp -d); trap 'rm -rf "$out"' EXIT; }
npx --no-install tsc --outDir "$out" >/tmp/stationowl-tsc.log 2>&1 \
  || { head -20 /tmp/stationowl-tsc.log; echo "web: does not compile"; exit 1; }
if [ "$1" = "--check" ]; then
  diff -rq "$out" dist >/tmp/stationowl-web.log \
    || { head -5 /tmp/stationowl-web.log; echo "web: dist is out of date, run bash scripts/web.sh"; exit 1; }
fi
echo "web: ok"
