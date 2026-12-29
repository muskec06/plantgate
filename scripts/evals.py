#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""Tasks for an agent, and an examiner that needs no opinion.

A task is a folder in evals/: `brief.md` is what the agent is told, `exam.json` what the examiner
knows, `exam.req` requirements that the agent does not see. The agent starts with the files of
`start` and changes them; a question is answered in `answer.txt`.

  python3 scripts/evals.py --list
  python3 scripts/evals.py --start <task> <folder>   the brief and the files an agent begins with
  python3 scripts/evals.py <task> <folder>           examines what is in the folder
  python3 scripts/evals.py --self-test               a good answer passes and each damaged one fails

In exam.json:
  start    a folder with .plant files, from the root of the repository; without it nothing
  good     {"from": folder, "edits": [[file, old, new], …], "answer": text}
  damaged  [{"fails": word of the reason, "edits": […], "answer": text}, …], each from the good one
  compare  "signals": the same tags, sources and alarms; names of equipment are free
           "all": everything but labels, texts and places on the screen
  allowed  so many `allow` lines at most
  language texts in this language, everywhere
  only     the one file the brief names; a copy that lies beside it is no part of the plant
  files    {name in the agent's folder: file from the root of the repository}, beside the plant
  review   false: findings of `review` are no fault here
  texts    true: also the texts of signals and alarms stay
  words    so many words at most in the plant, without comments
  parts    {"of": {equipment: kind}, "catalogue": {kind: [[properties, price], …]}, "free": {kind: [property, …]},
           "budget": number, "apart": {"of": [equipment], "low": property, "high": property, "least": number}}:
           each of these is replaced by one of the catalogue, and nothing else differs from the start
  log      {"file": CSV from the root, "answer": name of a scenario, "within": {tag: number}, "rows": so
           many may be further off, "events": at most}: the scenario has to give this log
  answer   {"1": {"words": [all of them, no other id]}, "2": {"near": number, "within": number}}
"""

import argparse
import concurrent.futures
import csv
import io
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
TASKS = ROOT / "evals"
PROGRAM = os.environ.get("STATIONOWL", str(ROOT / "target/debug/stationowl"))
TEXTS = {"label", "text", "hints", "reason"}
FREE = {"plant", "unit", "node", "equipment", "connection", "alarm", "screen", "allow", "text"}


def run(*args):
    done = subprocess.run([PROGRAM, *map(str, args)], capture_output=True, text=True, timeout=60)
    return done.returncode, done.stdout + done.stderr


def rows(*args):
    code, text = run(*args, "--csv")
    if code != 0:
        raise ValueError(text.strip())
    return list(csv.DictReader(io.StringIO(text)))


def tasks():
    return sorted(p.parent.name for p in TASKS.glob("*/exam.json"))


def exam_of(task):
    return json.loads((TASKS / task / "exam.json").read_text(encoding="utf-8"))


def plants(source, target, only="*.plant"):
    """Copies the .plant files, and nothing that would give an answer away."""
    for file in sorted(pathlib.Path(source).glob(only)):
        shutil.copy(file, pathlib.Path(target) / file.name)


def first(text, lines=3):
    return " / ".join(text.strip().splitlines()[:lines])


def alarms(folder):
    """Without their ids: how the second one in a direction is called is free."""
    keys = ("condition", "priority", "delay_s")
    return {(r["alarm"].rpartition("/")[0], *(r[k] for k in keys)) for r in rows("alarms", folder)}


def differences(good, folder, exam):
    signals = exam["compare"] == "signals"
    out = []
    for r in rows("plan", good, folder):
        if r["field"] in TEXTS or r["change"] == "note" or r["kind"] in ("text", "allow", "screen"):
            continue
        if signals and (r["kind"] in FREE or r["field"] == "on"):
            continue
        change = " ".join(filter(None, (r["change"], r["kind"], r["id"], r["field"])))
        out.append(change + (f": {r['after']} instead of {r['before']}" if r["field"] else ""))
    if signals:
        want, have = alarms(good), alarms(folder)
        out += [f"alarm missing: {' '.join(a)}" for a in sorted(want - have)]
        out += [f"alarm too many: {' '.join(a)}" for a in sorted(have - want)]
    return out


def other_text(good, folder):
    for what, id_, column in (("tags", "tag", "label"), ("alarms", "alarm", "text")):
        want = {r[id_]: r[column] for r in rows(what, good)}
        for r in rows(what, folder):
            if r[column] != want.get(r[id_], r[column]):
                return f"'{r[column]}' of {r[id_]} instead of '{want[r[id_]]}'"
    return None


def untranslated(folder, language):
    for what in ("tags", "alarms"):
        column = "label" if what == "tags" else "text"
        plain, other = rows(what, folder), rows(what, folder, "--lang", language)
        for a, b in zip(plain, other):
            if a[column] and a[column] == b[column]:
                return f"'{a[column]}' has no text in {language}"
    return None


def answered(text, wanted):
    lines = dict(re.findall(r"^\s*(\d+)\s*[:.)]\s*(.*?)\s*$", text, re.M))
    for number, want in wanted.items():
        got = lines.get(number)
        if got is None:
            return f"answer {number} is missing"
        if "near" in want:
            found = re.search(r"-?\d+(?:\.\d+)?", got)
            if not found or abs(float(found[0]) - want["near"]) > want["within"]:
                return f"answer {number} is wrong: {got}"
        else:
            words = set(re.findall(r"[A-Za-z0-9_]+(?:/[A-Za-z0-9_]+)+|\d+", got))
            if words != set(want["words"]):
                return f"answer {number} is wrong: {got}"
    return None


def begin(task, folder):
    """What an agent finds, beside the brief."""
    exam = exam_of(task)
    if "start" in exam:
        plants(ROOT / exam["start"], folder)
    for name, source in exam.get("files", {}).items():
        shutil.copy(ROOT / source, pathlib.Path(folder) / name)


def properties(text):
    """`flow 18 m3/h mode manual` as {"flow": "18 m3/h", "mode": "manual"}."""
    words = r"flow|pressure|volume|precharge|drop|mode|control|start|stop"
    return dict(re.findall(rf"\b({words}) (.+?)(?= (?:{words}) |$)", text))


def number(text):
    return float(re.match(r"-?[\d.]+", text)[0])


def chosen(old, folder, parts):
    """None when only parts of the catalogue were changed and they are not too dear."""
    have = {}
    for r in rows("plan", old, folder):
        if r["field"] in TEXTS or r["change"] == "note" or r["kind"] in ("text", "allow", "screen"):
            continue
        if (r["change"], r["kind"], r["field"]) != ("changed", "equipment", "properties") or r["id"] not in parts["of"]:
            return f"{r['change']} {r['kind']} {r['id']} {r['field']}, which was to stay".replace("  ", " ")
        have[r["id"]] = r["before"], r["after"]
    price = 0
    for id_, kind in parts["of"].items():
        if id_ not in have:
            return f"parts: {id_} is still the old one"
        before, after = map(properties, have[id_])
        kinds = parts["catalogue"][kind]
        found = [cost for spec, cost in kinds if properties(spec).items() <= after.items()]
        if not found:
            return f"parts: {id_} is not in the catalogue"
        price += found[0]
        free = set(parts["free"].get(kind, [])) | set(properties(kinds[0][0]))
        rest = lambda p: {k: v for k, v in p.items() if k not in free}
        if rest(before) != rest(after):
            return f"parts: {id_} is changed in something else"
        if id_ in parts["apart"]["of"]:
            low, high, least = (parts["apart"][k] for k in ("low", "high", "least"))
            if number(after[high]) - number(after[low]) < least - 1e-9:
                return f"parts: {low} and {high} of {id_} are too near"
    return f"parts: {price}, more than {parts['budget']}" if price > parts["budget"] else None


def same_log(task, folder, log):
    """None when the scenario gives the log."""
    file = folder / log["answer"]
    if not file.is_file():
        return f"there is no {log['answer']}"
    events = re.findall(r"^\s*at\s+\S+\s+s\s+(?!expect\b)(\w+)", file.read_text(encoding="utf-8"), re.M)
    if len(events) > log["events"]:
        return f"log: {len(events)} events, more than {log['events']}"
    want = list(csv.reader(io.StringIO((ROOT / log["file"]).read_text(encoding="utf-8"))))
    with tempfile.TemporaryDirectory() as place:
        # the plant as it was, whatever became of it in the folder, and a run as long as the log
        plants(ROOT / exam_of(task)["start"], place)
        text = re.sub(r"^\s*run\s.*$", "", file.read_text(encoding="utf-8"), flags=re.M)
        scenario = pathlib.Path(place) / "answer.scenario"
        scenario.write_text(f"{text.rstrip()}\nrun {want[-1][0]} s\n", encoding="utf-8")
        every = int(want[2][0]) - int(want[1][0])
        code, out = run("sim", place, "--scenario", scenario, "--tags", ",".join(want[0][1:]), "--every", every, "--csv")
    if code != 0:
        return f"log: {first(out)}"
    have = [r for r in csv.reader(io.StringIO(out)) if len(r) == len(want[0])]
    if len(have) != len(want):
        return f"log: {len(have)} rows instead of {len(want)}"
    off = [w[0] for h, w in zip(have[1:], want[1:])
           if any(abs(float(a) - float(b)) > log["within"][t] for a, b, t in zip(h[1:], w[1:], want[0][1:]))]
    return f"log: {len(off)} rows differ, first at {off[0]} s" if len(off) > log["rows"] else None


def examine(task, folder):
    """None when the task is done, else the first reason why not."""
    exam, folder = exam_of(task), pathlib.Path(folder)
    if "answer" in exam:
        file = folder / "answer.txt"
        if not file.is_file():
            return "there is no answer.txt"
        return answered(file.read_text(encoding="utf-8", errors="replace"), exam["answer"])
    if "log" in exam:
        return same_log(task, folder, exam["log"])
    with tempfile.TemporaryDirectory() as place:
        good, copy = pathlib.Path(place) / "good", pathlib.Path(place) / "plant"
        good.mkdir()
        copy.mkdir()
        prepare(exam, good)
        plants(folder, copy, exam.get("only", "*.plant"))
        code, text = run("check", copy)
        if code != 0 or " 0 warnings" not in text:
            return f"check: {first(text)}"
        code, text = run("review", copy)
        if code != 0 and exam.get("review", True):
            return f"review: {first(text)}"
        text = "".join(p.read_text(encoding="utf-8") for p in copy.glob("*.plant"))
        words = len(re.sub(r"^\s*#.*$", "", text, flags=re.M).split())
        if words > exam.get("words", words):
            return f"words: {words}, more than {exam['words']}"
        allowed = len(re.findall(r"^\s*allow\s", text, re.M))
        if allowed > exam["allowed"]:
            return f"review: {allowed} allow lines, more than there is reason for"
        if "parts" in exam:
            wrong = chosen(ROOT / exam["start"], copy, exam["parts"])
            if wrong:
                return wrong
        else:
            wrong = differences(good, copy, exam)
        if wrong:
            return f"differs: {'; '.join(wrong[:3])}" + (f"; {len(wrong) - 3} more" if len(wrong) > 3 else "")
        if exam.get("texts"):
            wrong = other_text(good, copy)
            if wrong:
                return f"text: {wrong}"
        if "language" in exam:
            try:
                wrong = untranslated(copy, exam["language"])
            except ValueError as e:
                wrong = first(str(e))
            if wrong:
                return f"language: {wrong}"
        requirements = TASKS / task / "exam.req"
        if requirements.is_file():
            shutil.copy(requirements, copy / "exam.req")
            code, text = run("verify", copy)
            if code != 0:
                return f"verify: {first(chr(10).join(re.findall(r'^NOT MET.*|^.*error.*', text, re.M)) or text)}"
    return None


def edit(folder, edits):
    for name, old, new in edits:
        file = pathlib.Path(folder) / name
        text = file.read_text(encoding="utf-8")
        if old not in text:
            raise ValueError(f"'{old}' is not in {name}")
        file.write_text(text.replace(old, new, 1), encoding="utf-8")


def prepare(exam, folder):
    """The good answer."""
    good = exam["good"]
    if "from" in good:
        plants(ROOT / good["from"], folder)
    edit(folder, good.get("edits", []))
    if "answer" in good:
        (pathlib.Path(folder) / "answer.txt").write_text(good["answer"], encoding="utf-8")
    if "scenario" in good:
        (pathlib.Path(folder) / exam["log"]["answer"]).write_text(good["scenario"], encoding="utf-8")


def self_test(task):
    exam, faults = exam_of(task), []
    for damage in [None, *exam["damaged"]]:
        with tempfile.TemporaryDirectory() as folder:
            prepare(exam, folder)
            if damage:
                edit(folder, damage.get("edits", []))
                if "answer" in damage:
                    (pathlib.Path(folder) / "answer.txt").write_text(damage["answer"], encoding="utf-8")
            reason = examine(task, folder)
        if damage is None and reason:
            faults.append(f"{task}: the good answer fails: {reason}")
        elif damage and (not reason or damage["fails"] not in reason):
            faults.append(f"{task}: should fail with '{damage['fails']}': {reason}")
    return 1 + len(exam["damaged"]), faults


def main():
    parser = argparse.ArgumentParser(description="Tasks for an agent and their examiner.")
    parser.add_argument("--list", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--start", action="store_true")
    parser.add_argument("task", nargs="?", choices=tasks())
    parser.add_argument("folder", nargs="?")
    args = parser.parse_args()
    if args.list:
        print("\n".join(tasks()))
        return
    if args.self_test:
        with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
            done = list(pool.map(self_test, tasks()))
        faults = [fault for _, all_ in done for fault in all_]
        if faults:
            sys.exit("evals: " + "\n".join(faults))
        print(f"evals: ok ({len(done)} tasks, {sum(n for n, _ in done)} answers examined)")
        return
    if not args.folder:
        parser.error("a task and a folder")
    if args.start:
        folder = pathlib.Path(args.folder)
        folder.mkdir(parents=True, exist_ok=True)
        if any(folder.iterdir()):
            sys.exit(f"evals: {folder} is not empty")
        shutil.copy(TASKS / args.task / "brief.md", folder / "brief.md")
        begin(args.task, folder)
        return
    reason = examine(args.task, args.folder)
    print(f"{args.task}: {'fail: ' + reason if reason else 'pass'}")
    sys.exit(1 if reason else 0)


if __name__ == "__main__":
    main()
