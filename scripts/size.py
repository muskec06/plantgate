#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""What an author writes with stationowl against what the same plant is as lists and screens.

The other side is made by stationowl itself, so both hold the same plant: the list of tags with its
addresses, the list of alarms, and the screens as plain text with one line for each symbol, pipe,
value and text (`render --text`). That is less than any drawing format needs. Units that are equal
but for their name and address count once, as if a tool for drawing had templates as well. No
product of anybody else is measured here, and lines are not hours.

  python3 scripts/size.py [--check]     writes results/size.json, or says that it is out of date
"""

import difflib
import json
import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
RESULTS = ROOT / "results" / "size.json"
PROGRAM = ROOT / "target" / "debug" / "stationowl"


def told(*args):
    done = subprocess.run([PROGRAM, *map(str, args)], capture_output=True, text=True, timeout=60, check=True)
    return done.stdout.splitlines()


def source(folder):
    """Without empty lines and comments."""
    lines = [line for p in sorted(pathlib.Path(folder).glob("*.plant")) for line in p.read_text(encoding="utf-8").splitlines()]
    return [line for line in lines if line.strip() and not line.strip().startswith("#")]


def once(blocks):
    """Of blocks that differ in numbers only, the first one."""
    seen = {}
    for block in blocks:
        seen.setdefault(re.sub(r"\d+", "#", "\n".join(block)), block)
    return [line for block in seen.values() for line in block]


def sides(folder):
    tags, alarms = told("tags", folder, "--csv")[1:], told("alarms", folder, "--csv")[1:]
    screens, text = [], told("render", folder, "--text")
    for line in filter(None, text):
        if line.startswith("screen "):
            screens.append([])
        screens[-1].append(line)
    return tags, alarms, screens


def size(lines):
    return {"lines": len(lines), "words": sum(len(re.findall(r"[^\s,/]+", line)) for line in lines)}


def example(folder):
    tags, alarms, screens = sides(folder)
    single = once([t] for t in tags) + once([a] for a in alarms) + once(screens)
    whole = tags + alarms + [line for screen in screens for line in screen]
    return {"written": size(source(folder)), "tags": len(tags), "alarms": len(alarms), "screens": len(screens),
            "derived": size(whole), "derived_equal_units_once": size(single)}


def touched(old, new):
    """Lines that are new or different."""
    return sum(line.startswith("+ ") for line in difflib.ndiff(old, new))


def one_more_pump():
    start = ROOT / "examples" / "pump-station"
    with tempfile.TemporaryDirectory() as folder:
        text = (start / "plant.plant").read_text(encoding="utf-8")
        assert text.count("use PUMP x 3") == 1
        new = pathlib.Path(folder) / "plant.plant"
        new.write_text(text.replace("use PUMP x 3", "use PUMP x 4"), encoding="utf-8")
        before, after = sides(start), sides(folder)
        flat = [[line for screen in s[2] for line in screen] for s in (before, after)]
        return {"written": touched(source(start), source(folder)), "tags": touched(before[0], after[0]),
                "alarms": touched(before[1], after[1]), "screen": touched(*flat)}


def measure():
    examples = {p.name: example(p) for p in sorted((ROOT / "examples").iterdir()) if p.is_dir()}
    return {"examples": examples, "one_more_pump": one_more_pump()}


def main():
    new = json.dumps(measure(), indent=1) + "\n"
    if "--check" in sys.argv:
        if not RESULTS.exists() or RESULTS.read_text(encoding="utf-8") != new:
            sys.exit("sizes: out of date, run python3 scripts/size.py")
    else:
        RESULTS.write_text(new, encoding="utf-8")
    print("sizes: ok")


if __name__ == "__main__":
    main()
