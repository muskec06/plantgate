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
PROGRAM = os.environ.get("PLANTGATE", str(ROOT / "target/debug/plantgate"))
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


def plants(source, target):
    """Copies the .plant files, and nothing that would give an answer away."""
    for file in sorted(pathlib.Path(source).glob("*.plant")):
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
        if r["field"] in TEXTS or r["kind"] in ("text", "allow", "screen"):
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


def examine(task, folder):
    """None when the task is done, else the first reason why not."""
    exam, folder = exam_of(task), pathlib.Path(folder)
    if "answer" in exam:
        file = folder / "answer.txt"
        if not file.is_file():
            return "there is no answer.txt"
        return answered(file.read_text(encoding="utf-8", errors="replace"), exam["answer"])
    with tempfile.TemporaryDirectory() as place:
        good, copy = pathlib.Path(place) / "good", pathlib.Path(place) / "plant"
        good.mkdir()
        copy.mkdir()
        prepare(exam, good)
        plants(folder, copy)
        code, text = run("check", copy)
        if code != 0 or " 0 warnings" not in text:
            return f"check: {first(text)}"
        code, text = run("review", copy)
        if code != 0:
            return f"review: {first(text)}"
        text = "".join(p.read_text(encoding="utf-8") for p in copy.glob("*.plant"))
        allowed = len(re.findall(r"^\s*allow\s", text, re.M))
        if allowed > exam["allowed"]:
            return f"review: {allowed} allow lines, more than there is reason for"
        wrong = differences(good, copy, exam)
        if wrong:
            return f"differs: {'; '.join(wrong[:3])}" + (f"; {len(wrong) - 3} more" if len(wrong) > 3 else "")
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
                return f"verify: {first(text)}"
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
        start = exam_of(args.task).get("start")
        if start:
            plants(ROOT / start, folder)
        return
    reason = examine(args.task, args.folder)
    print(f"{args.task}: {'fail: ' + reason if reason else 'pass'}")
    sys.exit(1 if reason else 0)


if __name__ == "__main__":
    main()
