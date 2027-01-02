#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""Does what docs/guide says, page after page in one empty folder, and compares what comes out.

A block ```KIND name.ext is a file, ```KIND +name.ext goes on with it. In a ```console block a line
with `$ ` is a command and what follows is what it says; `…` instead means that it may say
anything. A command with & at its end runs until the page is over, but for `serve … --data`, which
the next pages need too. The picture in the guide is the one that its commands draw.

  python3 scripts/guide-test.py [--update] [--keep folder]     --update writes what comes out
"""

import os
import pathlib
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
GUIDE = ROOT / "docs" / "guide"
PROGRAMS = ROOT / "target" / "debug"
BLOCK = re.compile(r"^```(\w+)(?: (\+?)(\S+))?\n(.*?)^```$", re.M | re.S)
PORTS = {"8420": 0, "15020": 0}


def free():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def there(port):
    with socket.socket() as s:
        s.settimeout(0.5)
        return s.connect_ex(("127.0.0.1", port)) == 0


def still(text):
    """Without what is different every time."""
    for name, port in PORTS.items():
        text = text.replace(f":{port}", f":{name}")
    text = re.sub(r"\b[0-9a-f]{64}\b", "5f7d…", text)
    text = re.sub(r"\d{4}-\d\d-\d\dT[\d:.]+Z", "2026-12-28T10:00:00Z", text)
    text = re.sub(r"\d{4}-\d\d-\d\d((?:\.\d+)?\.log)", r"2026-12-28\1", text)
    text = re.sub(r"\b[\d.]+ ms\b", "1 ms", text)
    text = re.sub(r"\d+ (bytes|kB) in|, \d+ (bytes|kB),", lambda m: re.sub(r"\d+", "4000", m[0]), text)
    return "\n".join(line.rstrip() for line in text.strip().splitlines())


class Tour:
    def __init__(self, folder):
        self.folder, self.running, self.faults = folder, [], []
        self.env = {**os.environ, "PATH": f"{PROGRAMS}:{os.environ['PATH']}"}

    def run(self, command):
        for name, port in PORTS.items():
            command = command.replace(name, str(port))
        if not command.endswith("&"):
            done = subprocess.run(["bash", "-o", "pipefail", "-c", command], cwd=self.folder, env=self.env, text=True,
                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=60)
            return done.returncode, done.stdout
        words = command.removesuffix("&").split()
        port = PORTS["15020"]
        if "serve" in words:
            port = PORTS["8420"]
            words += ["--port", str(port)]
            # a page that starts its own server asks the reader to end the one before
            self.end(True)
        child = subprocess.Popen([PROGRAMS / words[0], *words[1:]], cwd=self.folder, text=True,
                                 stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        self.running.append((child, "--data" in words))
        said = child.stdout.readline()
        for _ in range(100):
            if there(port):
                return 0, said
            time.sleep(0.1)
        return 1, "nobody answers"

    def end(self, everything):
        for child, stays in self.running:
            if everything or not stays:
                child.terminate()
                child.wait(timeout=20)
        self.running = [] if everything else [r for r in self.running if r[1]]

    def console(self, page, body):
        out, expected = [], re.split(r"^(?=\$ )", body, flags=re.M)
        for part in filter(None, expected):
            line, _, want = part.partition("\n")
            code, said = self.run(line[2:])
            said, want = still(said), want.strip()
            # a mistake in the text of a plant would be 1; the guide shows none
            if code != 0:
                self.faults.append(f"{page}: '{line}' ends with {code}:\n{said}")
            if want != "…" and want != said:
                self.faults.append(f"{page}: '{line}' says\n{said}")
            shown = want if want == "…" else said
            out.append(line + "\n" + (shown + "\n" if shown else ""))
        return "".join(out)

    def page(self, path):
        text = path.read_text(encoding="utf-8")

        def block(found):
            kind, more, name, body = found.groups()
            if kind == "console":
                return f"```console\n{self.console(path.name, body)}```"
            if name:
                file = self.folder / name
                file.parent.mkdir(parents=True, exist_ok=True)
                with file.open("a" if more else "w", encoding="utf-8") as f:
                    f.write(body)
            return found[0]

        new = BLOCK.sub(block, text)
        self.end(False)
        return text, new


def main():
    keep = sys.argv[sys.argv.index("--keep") + 1] if "--keep" in sys.argv else None
    folder = pathlib.Path(keep or tempfile.mkdtemp())
    folder.mkdir(parents=True, exist_ok=True)
    for name in PORTS:
        PORTS[name] = free()
    tour, commands, pages = Tour(folder), 0, sorted(GUIDE.glob("*.md"), key=lambda p: int(p.name.split("-")[0]))
    try:
        for path in pages:
            old, new = tour.page(path)
            commands += new.count("\n$ ")
            if "--update" in sys.argv and old != new:
                path.write_text(new, encoding="utf-8")
        drawn, kept = folder / "screens" / "PH.svg", GUIDE / "screens" / "PH.svg"
        if "--update" in sys.argv:
            kept.parent.mkdir(exist_ok=True)
            shutil.copy(drawn, kept)
        elif drawn.read_bytes() != kept.read_bytes():
            tour.faults.append("another picture is drawn now")
    finally:
        tour.end(True)
        if not keep:
            shutil.rmtree(folder)
    faults = [f for f in tour.faults if "--update" not in sys.argv or " ends with " in f]
    if faults:
        sys.exit("guide: " + "\n".join(faults[:5]))
    print(f"guide: ok ({len(pages)} pages, {commands} commands)")


if __name__ == "__main__":
    main()
