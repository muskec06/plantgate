#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""Texts of the page and of the playground: every key is used, and no text for people stands outside the table.

That both languages have every key is checked by the compiler (web/src/text.ts)."""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# words that are the same in every language
SAME = {"stationowl", "CSV"}

# a child of an element, a textContent, or an attribute that is read out
SHOWN = re.compile(r'(?:\}, |textContent = |(?:title|placeholder|"aria-label"): )"([^"]*[A-Za-z]{2,}[^"]*)"')


def look(source):
    table = (source / "text.ts").read_text(encoding="utf-8")
    keys = re.findall(r"^  (\w+): \"", table.split("const tr", 1)[0], re.M)
    code = {p.name: p.read_text(encoding="utf-8") for p in source.glob("*.ts") if p.name != "text.ts"}
    everything = "\n".join(code.values())
    faults = [f"text.ts: '{key}' is not used" for key in keys if f'"{key}"' not in everything]
    for name, text in sorted(code.items()):
        for number, line in enumerate(text.splitlines(), 1):
            for word in SHOWN.findall(line):
                if word not in SAME:
                    faults.append(f"{name}:{number}: '{word}' belongs into text.ts")
    if len(keys) < 20:
        faults.append("text.ts: the table was not found")
    return len(keys), [f"{source.parent.name}/src/{fault}" for fault in faults]


counts, faults = zip(*(look(ROOT / part / "src") for part in ("web", "playground")))
faults = [fault for part in faults for fault in part]
print("\n".join(faults) if faults else f"texts: ok ({' + '.join(map(str, counts))} keys)")
sys.exit(1 if faults else 0)
