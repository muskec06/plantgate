#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""Writes the example table of README.md from `stationowl stats`, its picture, and the numbers of
the last load test from results/load-test.json (made by scripts/load-test.py), and the runs of
agents from results/evals.json.

--check changes nothing and fails when the table is out of date. Both fail when an example has
an error or a warning."""
import json
import pathlib
import re
import statistics
import subprocess
import sys
import tempfile

root = pathlib.Path(__file__).resolve().parent.parent
BEGIN, END = "<!-- examples:begin -->", "<!-- examples:end -->"
COLUMNS = ["source lines", "units", "equipment", "tags", "alarms"]


def stationowl(*args):
    command = ["cargo", "run", "-q", "-p", "stationowl-cli", "--", *args]
    return subprocess.run(command, cwd=root, capture_output=True, text=True, check=False)


lines = [
    "| Example | " + " | ".join(c.capitalize() for c in COLUMNS) + " |",
    "| --- |" + " ---: |" * len(COLUMNS),
]
for folder in sorted(p for p in (root / "examples").iterdir() if p.is_dir()):
    path = f"examples/{folder.name}"
    check = stationowl("check", path)
    if check.returncode != 0 or not check.stdout.rstrip().endswith(" 0 warnings"):
        sys.exit(f"readme-numbers: {path} is not clean\n{check.stdout[-2000:]}{check.stderr[-2000:]}")
    screens = stationowl("render", path, "--quality")
    if screens.returncode != 0 or "is cut" in screens.stdout:
        sys.exit(f"readme-numbers: the screens of {path} have faults\n{screens.stdout[-2000:]}")
    stats = stationowl("stats", path).stdout
    numbers = [re.search(rf"^{c}: (\d+)", stats, re.M).group(1) for c in COLUMNS]
    lines.append(f"| [{folder.name}]({path}) | " + " | ".join(numbers) + " |")
table = "\n".join(lines)

readme = root / "README.md"
text = readme.read_text(encoding="utf-8")
before, rest = text.split(BEGIN)
_, after = rest.split(END)
new = f"{before}{BEGIN}\n{table}\n{END}{after}"
load = json.loads((root / "results/load-test.json").read_text(encoding="utf-8"))
r, machine = load["result"], load["machine"]
rows = [
    ("Tags, all good at the end", f"{r['tags_good_at_end']} of {r['tags']} on {r['devices']} devices"),
    ("Scans, one each second and device", f"{r['scans']} of {r['scans_expected']}, {r['scans_late']} late"),
    ("Values that changed", f"{r['changed_values_per_second']} per second"),
    ("Processor", f"{r['cpu_percent_of_one_core']} % of one core"),
    ("Memory, at most", f"{r['memory_peak_mb']} MB"),
    ("History on disk", f"{r['history_mb_per_hour']} MB per hour"),
    ("From reading a value to a client",
     f"{r['read_to_client_ms_median']} ms median, {r['read_to_client_ms_99_percent']} ms for 99 %"),
]
load_table = "\n".join([
    f"One minute on {machine['date']}, {machine['cores']} cores of {machine['processor']}, {machine['system']}:",
    "", "| | |", "| --- | --- |", *(f"| {a} | {b} |" for a, b in rows)])
LOAD_BEGIN, LOAD_END = "<!-- load:begin -->", "<!-- load:end -->"
before, rest = new.split(LOAD_BEGIN)
_, after = rest.split(LOAD_END)
change = json.loads((root / "results/change-test.json").read_text(encoding="utf-8"))["result"]
load_table += (f"\n\nWith {change['changes']} changes of the plant (`stationowl apply`) within {change['seconds']:.0f} seconds: "
               f"{change['scans']} of {change['scans_expected']} scans, {change['scans_late']} late; "
               f"{change['memory_peak_mb']} MB at most.")
soak = json.loads((root / "results/soak-test.json").read_text(encoding="utf-8"))["result"]
load_table += (f"\n\nOver {soak['seconds'] / 60:.0f} minutes, while the same computer also ran other tests: "
               f"{soak['scans']} of {soak['scans_expected']} scans, {soak['scans_late']} late; "
               f"{soak['memory_mb_after_a_minute']} MB after the first minute and {soak['memory_mb']} MB at the end.")
told = json.loads((root / "results/mqtt-test.json").read_text(encoding="utf-8"))["result"]
load_table += (f"\n\nThe same values from {told['devices']} MQTT brokers, {told['seconds']:.0f} seconds, a message for each value and "
               f"second: {told['tags_good_at_end']} of {told['tags']} good at the end, {told['cpu_percent_of_one_core']} % of one core, "
               f"{told['memory_peak_mb']} MB at most, {told['read_to_client_ms_median']} ms median to a client.")
told = json.loads((root / "results/mqtt-tls-test.json").read_text(encoding="utf-8"))["result"]
load_table += (f" Over TLS: {told['tags_good_at_end']} of {told['tags']}, {told['cpu_percent_of_one_core']} %, "
               f"{told['memory_peak_mb']} MB, {told['read_to_client_ms_median']} ms.")
new = f"{before}{LOAD_BEGIN}\n{load_table}\n{LOAD_END}{after}"

card = (root / "docs" / "CARD.md").read_text(encoding="utf-8")
before, rest = new.split("<!-- card:begin -->")
_, after = rest.split("<!-- card:end -->")
new = (f"{before}<!-- card:begin -->\n[docs/CARD.md](docs/CARD.md): {len(card.splitlines())} lines, "
       f"{len(card.split())} words, {len(card.encode())} bytes.\n<!-- card:end -->{after}")

sizes = json.loads((root / "results" / "size.json").read_text(encoding="utf-8"))
rows = [f"| {name} | {s['written']['lines']} / {s['written']['words']} "
        f"| {s['derived_equal_units_once']['lines']} / {s['derived_equal_units_once']['words']} "
        f"| {s['derived']['lines']} / {s['derived']['words']} |" for name, s in sizes["examples"].items()]
more = sizes["one_more_pump"]
size_table = "\n".join([
    "Lines and words of a plant as it is written here, and of the same plant as lists of tags and alarms and as",
    "screens with one line for each symbol, pipe, value and text. stationowl makes both sides",
    "(`scripts/size.py`); no other product is measured, and lines are not hours.", "",
    "| Example | Written | Lists and screens, equal units once | Lists and screens, all |",
    "| --- | ---: | ---: | ---: |", *rows, "",
    f"One more pump in the pump station: {more['written']} line changes here, and {more['tags']} tags, "
    f"{more['alarms']} alarms and {more['screen']} lines of the screen are new or stand elsewhere there."])
before, rest = new.split("<!-- size:begin -->")
_, after = rest.split("<!-- size:end -->")
new = f"{before}<!-- size:begin -->\n{size_table}\n<!-- size:end -->{after}"

# how agents did: every recorded run, also those that failed or do not count
runs = json.loads((root / "results" / "evals.json").read_text(encoding="utf-8"))
agent_tables = []
for harness, model in sorted({(r.get("harness", "agent-run"), r["model"]) for r in runs}):
    mine = [r for r in runs if (r.get("harness", "agent-run"), r["model"]) == (harness, model)]
    rows = []
    for task in sorted({r["task"] for r in mine}):
        of = [r for r in mine if r["task"] == task]
        counted = [r for r in of if r["counts"]]
        middle = lambda key: statistics.median(r[key] for r in of)
        tokens = "tokens_work" if "tokens_work" in of[0] else "tokens_in"
        rows.append(f"| {task} | {sum(r['passed'] for r in counted)} of {len(counted)} | {len(of) - len(counted) or ''} "
                    f"| {middle('tool_calls'):.0f} | {middle(tokens) / 1000:.0f} | {middle('seconds'):.0f} |")
    counted = [r for r in mine if r["counts"]]
    days = sorted({r["date"] for r in mine})
    agent_tables += [f"**{model}** ({harness}, {' to '.join(dict.fromkeys((days[0], days[-1])))}): "
                     f"{sum(r['passed'] for r in counted)} of {len(counted)} runs passed.", "",
                     "| Task | Passed | Not counted | Tool calls | Thousand tokens | Seconds |",
                     "| --- | ---: | ---: | ---: | ---: | ---: |", *rows, ""]
before, rest = new.split("<!-- agents:begin -->")
_, after = rest.split("<!-- agents:end -->")
new = before + "<!-- agents:begin -->\n" + "\n".join(agent_tables).rstrip() + "\n<!-- agents:end -->" + after

# the picture in the README is a screen that this repository draws
picture = root / "docs" / "images" / "HPU.svg"
with tempfile.TemporaryDirectory() as folder:
    unit = "examples/hydraulic-unit"
    drawn = stationowl("render", unit, "--screen", "HPU", "--at", "310", "--out", folder,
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
