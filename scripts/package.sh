#!/usr/bin/env bash
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
# Makes target/package/stationowl-<version>-x86_64-linux.tar.gz: a static program that needs
# nothing on the computer, with its service, licences and examples. Nothing is published.
set -eo pipefail
cd "$(dirname "$0")/.."
target=x86_64-unknown-linux-musl log=/tmp/stationowl-package.log
fail() { tail -20 "$log"; echo "package: $1"; exit 1; }
rustup target list --installed | grep -q "$target" || rustup target add "$target" >"$log" 2>&1 || fail "no $target"
# TLS has parts in C (D-110)
command -v x86_64-linux-musl-gcc >/dev/null || { echo "package: no C compiler for musl: apt-get install musl-tools"; exit 1; }
cargo build --quiet --release --locked --target "$target" -p stationowl-cli >"$log" 2>&1 || fail "does not build"
version=$("target/$target/release/stationowl" --version | cut -d' ' -f2)
name=stationowl-$version-x86_64-linux
out=target/package
rm -rf "$out" && mkdir -p "$out/$name/examples"
cp "target/$target/release/stationowl" LICENSE docs/CARD.md packaging/{README.txt,install.sh,uninstall.sh,stationowl.service,options} "$out/$name/"
for example in examples/*/; do cp -r "$example" "$out/$name/examples/"; done
python3 scripts/notices.py >"$out/$name/NOTICES.txt"
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$out/$name/NOTICES-rust-library.html"
chmod -R u=rwX,go=rX "$out/$name"
(cd "$out/$name" && find . -type f ! -name SHA256SUMS -printf '%P\n' | LC_ALL=C sort | xargs sha256sum >SHA256SUMS)
# the same files give the same archive
time=$(git log -1 --format=%ct)
tar -C "$out" --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$time" -cf - "$name" | gzip -9n >"$out/$name.tar.gz"
(cd "$out" && sha256sum "$name.tar.gz" >"$name.tar.gz.sha256")
echo "package: ok ($out/$name.tar.gz, $(($(stat -c %s "$out/$name.tar.gz") / 1000)) kB)"
