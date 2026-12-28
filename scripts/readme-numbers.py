#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""Writes the example table of README.md from `plantgate stats`, and its picture.

--check changes nothing and fails when the table is out of date. Both fail when an example has
an error or a warning."""
import pathlib
import re
import subprocess
import sys
import tempfile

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
    screens = plantgate("render", path, "--quality")
    if screens.returncode != 0 or "is cut" in screens.stdout:
        sys.exit(f"readme-numbers: the screens of {path} have faults\n{screens.stdout[-2000:]}")
    stats = plantgate("stats", path).stdout
    numbers = [re.search(rf"^{c}: (\d+)", stats, re.M).group(1) for c in COLUMNS]
    lines.append(f"| [{folder.name}]({path}) | " + " | ".join(numbers) + " |")
table = "\n".join(lines)

readme = root / "README.md"
text = readme.read_text(encoding="utf-8")
before, rest = text.split(BEGIN)
_, after = rest.split(END)
new = f"{before}{BEGIN}\n{table}\n{END}{after}"
# the picture in the README is a screen that this repository draws
picture = root / "docs" / "images" / "HPU.svg"
with tempfile.TemporaryDirectory() as folder:
    unit = "examples/hydraulic-unit"
    drawn = plantgate("render", unit, "--screen", "HPU", "--at", "310", "--out", folder,
                      "--scenario", f"{unit}/pump-fault.scenario")
    if drawn.returncode != 0:
        sys.exit(f"readme-numbers: no picture\n{drawn.stderr[-2000:]}")
    svg = (pathlib.Path(folder) / "HPU.svg").read_text(encoding="utf-8")
if not picture.exists() or picture.read_text(encoding="utf-8") != svg:
    if "--check" in sys.argv:
        sys.exit("readme picture: out of date, run python3 scripts/readme-numbers.py")
    picture.parent.mkdir(exist_ok=True)
    picture.write_text(svg, encoding="utf-8")

if new == text:
    print("readme numbers: ok")
elif "--check" in sys.argv:
    sys.exit("readme numbers: out of date, run python3 scripts/readme-numbers.py")
else:
    readme.write_text(new, encoding="utf-8")
    print("readme numbers: updated")
