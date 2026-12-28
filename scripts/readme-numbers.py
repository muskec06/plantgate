#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""Writes the example table of README.md from `plantgate stats`.

--check changes nothing and fails when the table is out of date. Both fail when an example has
an error or a warning."""
import pathlib
import re
import subprocess
import sys

root = pathlib.Path(__file__).resolve().parent.parent
BEGIN, END = "<!-- examples:begin -->", "<!-- examples:end -->"
COLUMNS = ["source lines", "units", "equipment", "tags", "alarms"]


def plantgate(*args):
    command = ["cargo", "run", "-q", "-p", "plantgate-cli", "--", *args]
    return subprocess.run(command, cwd=root, capture_output=True, text=True, check=False)


lines = [
    "| Example | " + " | ".join(c.capitalize() for c in COLUMNS) + " |",
    "| --- |" + " ---: |" * len(COLUMNS),
]
for folder in sorted(p for p in (root / "examples").iterdir() if p.is_dir()):
    path = f"examples/{folder.name}"
    check = plantgate("check", path)
    if check.returncode != 0 or not check.stdout.rstrip().endswith(" 0 warnings"):
        sys.exit(f"readme-numbers: {path} is not clean\n{check.stdout[-2000:]}{check.stderr[-2000:]}")
    stats = plantgate("stats", path).stdout
    numbers = [re.search(rf"^{c}: (\d+)", stats, re.M).group(1) for c in COLUMNS]
    lines.append(f"| [{folder.name}]({path}) | " + " | ".join(numbers) + " |")
table = "\n".join(lines)

readme = root / "README.md"
text = readme.read_text(encoding="utf-8")
before, rest = text.split(BEGIN)
_, after = rest.split(END)
new = f"{before}{BEGIN}\n{table}\n{END}{after}"
if new == text:
    print("readme numbers: ok")
elif "--check" in sys.argv:
    sys.exit("readme numbers: out of date, run python3 scripts/readme-numbers.py")
else:
    readme.write_text(new, encoding="utf-8")
    print("readme numbers: updated")
