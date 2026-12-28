#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""Progress summary: steps by status from docs/STATUS.md, tests, source size. Raw data for reports."""
import pathlib
import re
import subprocess

root = pathlib.Path(__file__).resolve().parent.parent
status = (root / "docs" / "STATUS.md").read_text(encoding="utf-8")

steps = re.findall(r"^\| \[([^\]]+)\]\([^)]*\) \| (\w+) \|", status, re.M)
by = {}
for _, state in steps:
    by[state] = by.get(state, 0) + 1
next_step = re.search(r"\*\*Next step:\*\* (.+)", status)
done_phases = re.search(r"\*\*Completed phases:\*\* (.+)", status)

print(f"next step: {next_step.group(1) if next_step else '?'}")
print(f"completed phases: {done_phases.group(1) if done_phases else '?'}")
print("current phase steps: " + (", ".join(f"{k} {v}" for k, v in sorted(by.items())) or "none"))

files = subprocess.run(
    ["git", "ls-files", "*.rs"], cwd=root, capture_output=True, text=True, check=False
).stdout.split()
lines = 0
tests = 0
for f in files:
    text = (root / f).read_text(encoding="utf-8", errors="replace")
    lines += text.count("\n")
    tests += len(re.findall(r"^\s*#\[test\]", text, re.M))
print(f"rust: {len(files)} files, {lines} lines, {tests} tests")
decisions = (root / "docs" / "DECISIONS.md").read_text(encoding="utf-8")
print(f"decisions: {len(re.findall(r'^\| D-\d+', decisions, re.M))}")
