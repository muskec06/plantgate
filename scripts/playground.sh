#!/usr/bin/env bash
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
# Builds the playground: a folder of static files in target/playground that works at any address
# over HTTP. Nothing is published here; .github/workflows/pages.yml does that.
set -o pipefail
cd "$(dirname "$0")/.."
out=target/playground wasm=target/wasm32-unknown-unknown/release/stationowl_playground.wasm
log=/tmp/stationowl-playground.log
if command -v rustup >/dev/null 2>&1; then
  rustup target list --installed | grep -q wasm32-unknown-unknown \
    || rustup target add wasm32-unknown-unknown >"$log" 2>&1 || { tail -5 "$log"; echo "playground: no wasm32 target"; exit 1; }
fi
[ -d web/node_modules/typescript ] || bash scripts/web.sh --check || exit 1
cargo build --quiet --release --target wasm32-unknown-unknown -p stationowl-playground >"$log" 2>&1 \
  || { grep -A12 -E "^error" "$log" | head -40; echo "playground: does not build"; exit 1; }
rm -rf "$out" && mkdir -p "$out/examples" || exit 1
web/node_modules/.bin/tsc -p playground >"$log" 2>&1 \
  || { head -20 "$log"; echo "playground: the page does not compile"; exit 1; }
cp playground/index.html playground/style.css "$out/" && cp "$wasm" "$out/stationowl.wasm" && cp docs/CARD.md "$out/card.txt" || exit 1
# the page has one text: the plant first, then the other files of its folder
for example in examples/*/; do
  cat "$example/plant.plant" $(find "$example" -name '*.plant' ! -name plant.plant | LC_ALL=C sort) \
    > "$out/examples/$(basename "$example").plant" || exit 1
done
all=$(find "$out" -type f -exec cat {} + | wc -c) packed=$(find "$out" -type f -exec gzip -9c {} \; | wc -c)
echo "playground: ok ($((all / 1000)) kB, $((packed / 1000)) kB compressed)"
