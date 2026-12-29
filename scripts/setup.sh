#!/usr/bin/env bash
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
# Start of every session: make sure the Rust toolchain is there and the workspace builds.
set -o pipefail
cd "$(dirname "$0")/.."
if ! command -v cargo >/dev/null 2>&1; then
  [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
fi
if ! command -v cargo >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --profile minimal --component rustfmt --component clippy >/tmp/stationowl-rustup.log 2>&1 \
    || { tail -5 /tmp/stationowl-rustup.log; echo "setup: could not install Rust"; exit 1; }
  . "$HOME/.cargo/env"
fi
# CI takes the latest stable: an older clippy here misses warnings that turn main red
command -v rustup >/dev/null 2>&1 \
  && { timeout 120 rustup update stable --no-self-update >/tmp/stationowl-rustup.log 2>&1 \
    || echo "setup: Rust not updated (CI may see newer warnings)"; }
cargo build --workspace --quiet 2>/tmp/stationowl-build.log || { tail -20 /tmp/stationowl-build.log; exit 1; }
echo "setup: ok ($(cargo --version))"
