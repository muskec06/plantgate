#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""Prints the licences of everything from others that is in the program: the crates, the standard
library of Rust and musl. Fails when a licence is not one that CLAUDE.md allows."""

import collections
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = "x86_64-unknown-linux-musl"
ALLOWED = {"MIT", "BSD-2-Clause", "BSD-3-Clause", "Apache-2.0", "ISC", "Zlib", "MPL-2.0"}


def told(*command):
    return subprocess.run(command, cwd=ROOT, capture_output=True, text=True, check=True).stdout


tree = told("cargo", "tree", "-p", "stationowl-cli", "-e", "normal", "--target", TARGET, "--prefix", "none", "--format", "{p}")
used = {tuple(line.split()[:2]) for line in tree.splitlines()}
packages = json.loads(told("cargo", "metadata", "--format-version", "1", "--locked"))["packages"]
texts = collections.OrderedDict()
for p in sorted(packages, key=lambda p: p["name"]):
    if p["source"] is None or (p["name"], f"v{p['version']}") not in used:
        continue
    # "ISC AND (Apache-2.0 OR ISC)": one of each choice, and all of them
    parts = [set(re.split(r" OR |/", part.strip("() "))) for part in (p["license"] or "").split(" AND ")]
    each = [next((l for l in ("MIT", *sorted(ALLOWED)) if l in part), None) for part in parts]
    if None in each:
        sys.exit(f"notices: {p['name']} is under '{p['license']}'")
    chosen = " and ".join(dict.fromkeys(each))
    folder = pathlib.Path(p["manifest_path"]).parent
    short = chosen.split("-")[0].upper()
    files = sorted(f for f in folder.iterdir() if f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING")))
    file = next((f for f in files if short in f.name.upper()), files[0] if files else None)
    if file is None:
        sys.exit(f"notices: {p['name']} has no text of its licence")
    text = file.read_text(encoding="utf-8").strip()
    texts.setdefault(text, []).append(f"{p['name']} {p['version']} ({chosen})")
if not texts:
    sys.exit("notices: no crate was found")
print("stationowl itself is under the licence in LICENSE. These parts of it are by others.\n")
rust = pathlib.Path(told("rustc", "--print", "sysroot").strip()) / "share/doc/rustfmt/LICENSE-MIT"
version = told("rustc", "--version").split()[1]
parts = [([f"the standard library of Rust {version} (MIT)", "Copyright (c) The Rust Project Contributors"],
          rust.read_text(encoding="utf-8").strip())]
parts += [(names, text) for text, names in texts.items()]
for names, text in parts:
    print("-" * 72 + "\n" + "\n".join(names) + "\n\n" + text + "\n")
print("-" * 72 + "\n" + (ROOT / "packaging" / "musl-notice.txt").read_text(encoding="utf-8"))
