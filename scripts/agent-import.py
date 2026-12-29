#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""Records what agents of Claude Code did with the tasks in evals/, from their transcripts.

Another way than scripts/agent-run.py: no service is asked, the agents run elsewhere, each in a
folder MODEL-TASK-NUMBER made with `scripts/evals.py --start`, with the language card, the
program (`bin/stationowl`) and evals/RULES.md (RUNS replaced by that folder) in the folder above. This examines each folder, adds up its transcript, and looks
whether the agent touched anything else; such a run is recorded and not counted.

  python3 scripts/agent-import.py <folder of the runs> <folder of the transcripts>
  python3 scripts/agent-import.py --self-test
"""

import collections
import datetime
import fnmatch
import importlib.util
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
RESULTS = ROOT / "results" / "evals.json"
FILES = {"Bash", "Read", "Write", "Edit", "Glob", "Grep", "Monitor"}
# they load a tool, or wait for and stop what the agent itself began
WAITING = {"ToolSearch", "TaskStop", "TaskOutput"}
# not work of the agent: its report
REPORT = {"SubagentHandback"}

spec = importlib.util.spec_from_file_location("evals", ROOT / "scripts" / "evals.py")
evals = importlib.util.module_from_spec(spec)
spec.loader.exec_module(evals)


def outside(call, runs, own, begun=(), names=()):
    """The first thing in a tool call that is not the agent's own, or None. `begun` are the programs it
    left running, `names` all folders beside its own."""
    if call["name"] in WAITING:
        return None
    if call["name"] not in FILES:
        return call["name"]
    # what is written into a file is a text and no path
    text = json.dumps({k: v for k, v in call["input"].items()
                       if k not in ("content", "old_string", "new_string", "description")})
    allowed = tuple(f"{runs}/{name}" for name in (own, "CARD.md", "RULES.md", "bin/"))
    for path in re.findall(r"(?<![\w.:/*])/(?:home|root|tmp|etc|usr|var|opt)\b[^\s\"'\\;|&)]*", text):
        waits = re.fullmatch(r"/tmp/.*/tasks/(\w+)\.output", path)
        if waits and waits[1] in begun:
            continue
        # its own folder written with a star, when no other one is meant by it
        star = re.match(rf"{re.escape(str(runs))}/([^/]*\*[^/]*)", path)
        if star and fnmatch.filter({own, *names}, star[1]) == [own]:
            continue
        if path.rstrip("/") != str(runs) and not path.startswith(allowed):
            return path
    # writing to /dev/null is harmless, putting something in its place is not
    if re.search(r"\b(?:mv|ln|rm|mknod)\b[^;&|>\n]*\s/dev/", text):
        return "/dev"
    if re.search(r"\bfind\s+/(?:\s|$|\")", text):
        return "find /"
    # from a folder inside of its own, as many steps up lead no further than to its own
    inside = [d.strip("/").count("/") + 1 for d in re.findall(rf"\bcd (?:\S*/{re.escape(own)}/)?([\w-][\w/-]*)(?=[;&\s\\\"]|$)", text)
              if d.strip("/") != own]
    for path in re.findall(r"(?<![\w.])\.\.(?![.\d])[^\s\"'\\;|&)]*", text):
        up = re.match(r"(?:\.\.(?:/|$))*", path)[0].count("..")
        if inside and up <= max(inside):
            continue
        path = path[3 * max(inside, default=0):]
        if not path.startswith(("../bin", "../CARD.md", "../RULES.md", f"../{own}")):
            return path
    for task in evals.tasks():
        for other in re.findall(rf"\w+-{task}-\d+", text):
            if other != own:
                return other
    return None


def self_test():
    runs, own = pathlib.Path("/tmp/runs"), "a-add-pump-1"
    good = ["cp old.plant /dev/null", "cat /tmp/runs/CARD.md; cd /tmp/runs/a-add-pump-1; ../bin/stationowl check .", "cd /tmp/runs; ls a-add-pump-1",
            "sed -i 's/RUN1..RUN3/RUN1..RUN4/' plant.plant", "../bin/stationowl check plant.plant 2>/dev/null",
            "cd /tmp/runs/a-add*1; cat plant.plant", "mkdir t; cd t; cat ../old.plant; ../../bin/stationowl check .",
            "sleep 9; cat /tmp/x/tasks/b1.output"]
    bad = ["cat /home/user/stationowl/evals/add-pump/exam.json", "ls ..", "cat ../b-add-pump-1/plant.plant",
           "cd /tmp/runs; cat a-add-pump-2/plant.plant", "cp plant.plant /tmp/x", "find / -name exam.json",
           "cd /tmp/runs/*-1; cat plant.plant", "mv old.plant /dev/null", "cat ../old.plant", "cd t; cat ../../old.plant", "cat /tmp/x/tasks/b2.output"]
    for command in good + bad:
        found = outside({"name": "Bash", "input": {"command": command}}, runs, own, {"b1"}, {"b-add-pump-1"})
        if (found is None) != (command in good):
            sys.exit(f"agent-import: {command}: {found}")
    if outside({"name": "WebSearch", "input": {}}, runs, own) is None:
        sys.exit("agent-import: another tool is not seen")
    print(f"agent-import: ok ({len(good) + len(bad) + 1} calls)")


def one(path, runs):
    lines = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]
    talk = [e for e in lines if e.get("type") in ("user", "assistant")]
    prompt = json.dumps([e["message"]["content"] for e in talk if e["type"] == "user"][:2])
    found = re.search(rf"Your folder is {re.escape(str(runs))}/((\w+)-([\w-]+)-(\d+)) ", prompt)
    if not found:
        return None
    own, _, task, number = found.groups()
    begun = set(re.findall(r"background (?:with ID: |\(ID: )(\w+)", json.dumps(talk)))
    names = {p.name for p in runs.iterdir()}
    usage, calls, models, foreign = {}, collections.Counter(), set(), None
    for event in talk:
        if event["type"] != "assistant":
            continue
        message = event["message"]
        # one answer stands in several lines, each with its usage so far
        usage[message["id"]] = message["usage"]
        models.add(message["model"])
        for part in message["content"]:
            if part["type"] == "tool_use" and part["name"] not in REPORT:
                calls[part["name"]] += 1
                foreign = foreign or outside(part, runs, own, begun, names)
    total = lambda key: sum(u.get(key) or 0 for u in usage.values())
    turns = list(usage.values())
    size = lambda u: (u.get("input_tokens") or 0) + (u.get("cache_creation_input_tokens") or 0) + (u.get("cache_read_input_tokens") or 0)
    first, ended = (datetime.datetime.fromisoformat(talk[i]["timestamp"].replace("Z", "+00:00")) for i in (0, -1))
    reason = evals.examine(task, runs / own)
    return collections.OrderedDict(
        date=first.date().isoformat(), harness="claude-code", model=", ".join(sorted(models)), task=task,
        run=int(number), counts=foreign is None, passed=foreign is None and reason is None, reason=reason or "",
        end="said it is done" if foreign is None else f"looked elsewhere: {foreign}", turns=len(turns),
        tool_calls=sum(calls.values()), tools=dict(sorted(calls.items())),
        # what every agent of this kind carries before it has read a word of the task
        tokens_before=size(turns[0]), tokens_in=total("input_tokens") + total("cache_creation_input_tokens") + total("cache_read_input_tokens"),
        tokens_cached=total("cache_read_input_tokens"), tokens_out=total("output_tokens"),
        # the largest context less what was there before: the card, the brief and the work
        tokens_work=size(turns[-1]) + (turns[-1].get("output_tokens") or 0) - size(turns[0]),
        seconds=round((ended - first).total_seconds(), 1))


def main():
    if sys.argv[1:] == ["--self-test"]:
        return self_test()
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    runs, transcripts = (pathlib.Path(a).resolve() for a in sys.argv[1:3])
    # a run that was repeated, because its brief was corrected, counts once: the last one
    last = {}
    for path in transcripts.glob("agent-*.jsonl"):
        if (r := one(path, runs)):
            at = (r["model"], r["task"], r["run"])
            if at not in last or last[at][0] < path.stat().st_mtime:
                last[at] = (path.stat().st_mtime, r)
    records = [r for _, r in last.values()]
    records.sort(key=lambda r: (r["model"], r["task"], r["run"]))
    old = json.loads(RESULTS.read_text(encoding="utf-8")) if RESULTS.exists() else []
    key = lambda r: (r.get("harness"), r["date"], r["model"], r["task"], r["run"])
    new = {key(r) for r in records}
    records = [r for r in old if key(r) not in new] + records
    RESULTS.write_text(json.dumps(records, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    for r in records:
        said = "pass" if r["passed"] else "FAIL" if r["counts"] else "not counted"
        more = "" if r["passed"] else f"; {r['reason']}; {r['end']}"
        print(f"{r['model']} {r['task']} {r['run']}: {said}, {r['turns']} turns, {r['tool_calls']} calls, "
              f"{r['tokens_work']} work, {r['tokens_out']} out, {r['seconds']} s{more}")
    counted = [r for r in records if r["counts"]]
    print(f"{sum(r['passed'] for r in counted)} of {len(counted)} passed, {len(records) - len(counted)} not counted")


if __name__ == "__main__":
    main()
