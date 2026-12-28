#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""Lets a model do the tasks in evals/ and records how it went.

The model gets the language card, the brief, the tools of `plantgate mcp` and four tools for the
files of one empty folder; scripts/evals.py says afterwards whether the task is done. Any service
with the chat completions of OpenAI will do. Every run is recorded, also a failed one; one that
broke because of the service is told apart.

  python3 scripts/agent-run.py --url https://host/api/v1 --model NAME --budget 2.00 [--runs 3] [task …]
  python3 scripts/agent-run.py --self-test      against a made-up service on this computer

AGENT_KEY holds the key, if the service wants one. --budget is in the currency of the service and
needed for every service that is not on this computer: before a request that could go beyond it
all runs stop. A service that does not tell a cost is stopped by --tokens.
Results are added to results/evals.json, the talks are kept in target/agent-runs (not in git).
"""

import argparse
import collections
import concurrent.futures
import datetime
import http.server
import importlib.util
import ipaddress
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
RESULTS = ROOT / "results" / "evals.json"
TALKS = ROOT / "target" / "agent-runs"
TURNS, ANSWER, WAIT, TRIES = 40, 16_000, 300, 4

spec = importlib.util.spec_from_file_location("evals", ROOT / "scripts" / "evals.py")
evals = importlib.util.module_from_spec(spec)
spec.loader.exec_module(evals)

SYSTEM = """You work on industrial plants that are written as text for the program plantgate. \
Your files are in one folder; use the tools to read, write and check them. Do exactly what the \
brief says. When it is done, answer with one short sentence and no tool call.

"""


def tool(name, about, /, **arguments):
    properties = {k: {"type": "string", "description": v} for k, v in arguments.items()}
    schema = {"type": "object", "properties": properties, "required": list(arguments)}
    return {"type": "function", "function": {"name": name, "description": about, "parameters": schema}}


FILES = [
    tool("list_files", "The files in your folder."),
    tool("read_file", "The text of a file.", name="its name"),
    tool("write_file", "Writes a whole file, a new one or over the old one.", name="its name", text="all of it"),
    tool("replace_in_file", "Replaces a text that is in the file exactly once.",
         name="its name", old="the text as it is", new="the text instead"),
]


class Broken(Exception):
    """The service, not the model."""


class Purse:
    """What all runs together may spend. A request is asked for before it is made."""

    def __init__(self, budget, tokens):
        self.budget, self.tokens = budget, tokens
        self.spent, self.used, self.dearest = 0.0, 0, 0.0
        self.waiting, self.answers = 0, 0
        self.lock = threading.Condition()

    def open(self):
        with self.lock:
            # nobody knows a price before the first answer, so only one goes ahead
            self.lock.wait_for(lambda: self.answers or not self.waiting)
            # as dear as the dearest one so far, for each that is under way
            ahead = self.dearest * 1.5 * (self.waiting + 1)
            if self.budget is not None and self.spent + ahead > self.budget:
                return False
            if self.used >= self.tokens:
                return False
            self.waiting += 1
            return True

    def close(self, cost, tokens):
        with self.lock:
            self.waiting -= 1
            self.answers += 1
            self.lock.notify_all()
            self.spent += cost
            self.used += tokens
            self.dearest = max(self.dearest, cost)


class Hands:
    """The tools: files of one folder, and plantgate over its protocol."""

    def __init__(self, folder):
        self.folder, self.id = pathlib.Path(folder), 0
        self.mcp = subprocess.Popen([evals.PROGRAM, "mcp", str(folder)], text=True, encoding="utf-8",
                                    stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        listed = self.ask("tools/list", {})["tools"]
        # the card is in the prompt already
        listed = [t for t in listed if t["name"] != "card"]
        self.theirs = {t["name"] for t in listed}
        self.tools = FILES + [{"type": "function", "function": {
            "name": t["name"], "description": t["description"], "parameters": t["inputSchema"]}} for t in listed]

    def ask(self, method, params):
        self.id += 1
        meta = {"io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientCapabilities": {}}
        message = {"jsonrpc": "2.0", "id": self.id, "method": method, "params": {**params, "_meta": meta}}
        self.mcp.stdin.write(json.dumps(message) + "\n")
        self.mcp.stdin.flush()
        answer = json.loads(self.mcp.stdout.readline())
        if "error" in answer:
            raise ValueError(answer["error"]["message"])
        return answer["result"]

    def file(self, name):
        plain = isinstance(name, str) and name and not name.startswith(".") and pathlib.PurePath(name).name == name
        if not plain or (self.folder / name).is_symlink():
            raise ValueError("a file has a plain name such as plant.plant")
        return self.folder / name

    def use(self, name, arguments):
        """What the tool says. Mistakes of the model come back to it as text."""
        try:
            given = json.loads(arguments or "{}")
            if not isinstance(given, dict):
                raise ValueError("arguments are an object")
            if name in self.theirs:
                result = self.ask("tools/call", {"name": name, "arguments": given})
                return result["content"][0]["text"]
            if name == "list_files":
                return "\n".join(sorted(p.name for p in self.folder.iterdir())) or "no files"
            if name == "read_file":
                return self.file(given["name"]).read_text(encoding="utf-8")
            if name == "write_file":
                self.file(given["name"]).write_text(given["text"], encoding="utf-8")
                return "written"
            if name == "replace_in_file":
                file = self.file(given["name"])
                text = file.read_text(encoding="utf-8")
                count = text.count(given["old"])
                if count != 1:
                    return f"nothing changed: the old text is there {count} times"
                file.write_text(text.replace(given["old"], given["new"]), encoding="utf-8")
                return "replaced"
            return f"there is no tool '{name}'"
        except json.JSONDecodeError as e:
            return f"the arguments are not JSON: {e}"
        except KeyError as e:
            return f"the argument {e} is missing"
        except (OSError, ValueError, TypeError) as e:
            return str(e).replace(str(self.folder) + "/", "")

    def end(self):
        self.mcp.stdin.close()
        self.mcp.wait(timeout=70)


def request(url, key, body):
    """One answer of the service; what passes by itself is tried again."""
    head = {"Content-Type": "application/json", "User-Agent": "agent-run"}
    if key:
        head["Authorization"] = f"Bearer {key}"
    for attempt in range(TRIES):
        pause = 2.0 ** attempt
        try:
            ask = urllib.request.Request(url, json.dumps(body).encode(), head)
            with urllib.request.urlopen(ask, timeout=WAIT) as answer:
                told = json.loads(answer.read())
            if told.get("choices"):
                return told
            why = str(told.get("error", told))[:300]
        except urllib.error.HTTPError as e:
            why = f"{e.code}: {e.read(300).decode(errors='replace')}"
            if e.code not in (408, 429) and e.code < 500:
                raise Broken(why) from e
            wait = e.headers.get("Retry-After", "")
            pause = min(float(wait), 60) if wait.replace(".", "", 1).isdigit() else pause
        except (OSError, ValueError) as e:
            why = str(e)
        if attempt + 1 < TRIES:
            time.sleep(pause)
    raise Broken(why)


def one_run(args, purse, task, number):
    begun, record = time.time(), collections.OrderedDict(
        date=datetime.date.today().isoformat(), model=args.model, task=task, run=number)
    tokens, calls = collections.Counter(), collections.Counter()
    cost, turns, end = 0.0, 0, "too many turns"
    with tempfile.TemporaryDirectory() as folder:
        exam = evals.exam_of(task)
        if "start" in exam:
            evals.plants(ROOT / exam["start"], folder)
        brief = (evals.TASKS / task / "brief.md").read_text(encoding="utf-8")
        card = (ROOT / "docs" / "CARD.md").read_text(encoding="utf-8")
        talk = [{"role": "system", "content": SYSTEM + card}, {"role": "user", "content": brief}]
        hands = Hands(folder)
        try:
            while turns < args.turns:
                if not purse.open():
                    end = "budget"
                    break
                used, price = 0, 0.0
                try:
                    body = {"model": args.model, "messages": talk, "tools": hands.tools, "max_tokens": ANSWER}
                    told = request(args.url.rstrip("/") + "/chat/completions", args.key, body)
                    usage = told.get("usage") or {}
                    tokens["in"] += usage.get("prompt_tokens") or 0
                    tokens["out"] += usage.get("completion_tokens") or 0
                    tokens["cached"] += (usage.get("prompt_tokens_details") or {}).get("cached_tokens") or 0
                    used = (usage.get("prompt_tokens") or 0) + (usage.get("completion_tokens") or 0)
                    price = float(usage.get("cost") or 0)
                finally:
                    purse.close(price, used)
                cost += price
                turns += 1
                choice = told["choices"][0]
                message = {k: v for k, v in choice["message"].items() if v is not None}
                talk.append(message)
                wanted = message.get("tool_calls") or []
                if not wanted:
                    end = "cut off" if choice.get("finish_reason") == "length" else "said it is done"
                    break
                for call in wanted:
                    name = call["function"]["name"]
                    calls[name if name in {t["function"]["name"] for t in hands.tools} else "unknown"] += 1
                    said = hands.use(name, call["function"].get("arguments"))
                    talk.append({"role": "tool", "tool_call_id": call["id"], "content": said})
        except Broken as e:
            end = f"service: {e}"
        finally:
            hands.end()
        reason = evals.examine(task, folder)
        files = {p.name: p.read_text(encoding="utf-8", errors="replace") for p in pathlib.Path(folder).iterdir() if p.is_file()}
    # what the service or the budget cut short says nothing about the model
    counts = not end.startswith(("service", "budget"))
    record.update(counts=counts, passed=counts and reason is None, reason=reason or "", end=end, turns=turns,
                  tool_calls=sum(calls.values()), tools=dict(sorted(calls.items())),
                  tokens_in=tokens["in"], tokens_cached=tokens["cached"], tokens_out=tokens["out"],
                  cost=round(cost, 6), seconds=round(time.time() - begun, 1))
    args.keep.mkdir(parents=True, exist_ok=True)
    name = f"{record['date']}-{args.model.replace('/', '_')}-{task}-{number}.json"
    kept = json.dumps({"record": record, "talk": talk, "files": files}, indent=1, ensure_ascii=False)
    (args.keep / name).write_text(kept, encoding="utf-8")
    return record


def summary(records):
    counted = [r for r in records if r["counts"]]
    passed = sum(r["passed"] for r in counted)
    lines = [f"{r['task']} {r['run']}: {'pass' if r['passed'] else 'fail' if r['counts'] else 'broken'}, "
             f"{r['turns']} turns, {r['tool_calls']} calls, {r['tokens_in']}+{r['tokens_out']} tokens"
             + ("" if r["passed"] else f"; {r['end']}; {r['reason']}") for r in records]
    broken = len(records) - len(counted)
    lines.append(f"{passed} of {len(counted)} passed" + (f", {broken} broken and not counted" if broken else "")
                 + f"; cost {sum(r['cost'] for r in records):.4f}")
    return "\n".join(lines)


def run_all(args, tasks):
    purse = Purse(args.budget, args.tokens)
    jobs = [(task, n) for n in range(1, args.runs + 1) for task in tasks]
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.parallel) as pool:
        return list(pool.map(lambda job: one_run(args, purse, *job), jobs))


def local(url):
    host = urllib.parse.urlsplit(url).hostname or ""
    try:
        return host == "localhost" or ipaddress.ip_address(host).is_loopback
    except ValueError:
        return False


class Service(http.server.BaseHTTPRequestHandler):
    """A made-up service. The name of the model says how it behaves."""

    busy = set()

    def log_message(self, *_):
        pass

    def answer(self, status, body, head=()):
        data = json.dumps(body).encode()
        self.send_response(status)
        for k, v in (("Content-Type", "application/json"), ("Content-Length", str(len(data))), *head):
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(data)

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        how, talk = body["model"], body["messages"]
        step = sum(m["role"] == "assistant" for m in talk)
        if how == "busy" and how not in self.busy:
            self.busy.add(how)
            return self.answer(429, {"error": {"message": "later"}}, [("Retry-After", "0")])
        if how == "closed":
            return self.answer(402, {"error": {"message": "no credit"}})
        good = [
            [("read_file", {"name": "plant.plant"}), ("read_file", {"name": "../../etc/passwd"})],
            [("replace_in_file", {"name": "plant.plant", "old": "PUMP x 3", "new": "PUMP x 4"})],
            [("check", "{not json"), ("check", {}), ("nonsense", {})],
        ]
        plan = {"lazy": [], "lost": [[("list_files", {})]] * 99, "dear": [[("list_files", {})]] * 99}.get(how, good)
        message, reason = {"role": "assistant", "content": "It is done."}, "stop"
        if step < len(plan):
            calls = [{"id": f"c{step}{i}", "type": "function", "function": {
                "name": n, "arguments": a if isinstance(a, str) else json.dumps(a)}} for i, (n, a) in enumerate(plan[step])]
            message, reason = {"role": "assistant", "content": None, "tool_calls": calls}, "tool_calls"
        said = [m["content"] for m in talk if m["role"] == "tool"]
        if step == 3 and how == "good":
            want = ["PUMP x 3", "plain name", "replaced", "not JSON", "ok: 5 units", "no tool 'nonsense'"]
            if any(w not in s for w, s in zip(want, said)) or len(said) != len(want):
                return self.answer(400, {"error": {"message": f"the tools said {[s[:60] for s in said]}"}})
        usage = {"prompt_tokens": 1000, "completion_tokens": 10, "cost": 1.0 if how == "dear" else 0.001,
                 "prompt_tokens_details": {"cached_tokens": 900}}
        return self.answer(200, {"choices": [{"message": message, "finish_reason": reason}], "usage": usage})


def self_test():
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Service)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    want = {"good": ("said it is done", True, 4), "busy": ("said it is done", True, 4),
            "lazy": ("said it is done", False, 1), "lost": ("too many turns", False, 6),
            "dear": ("budget", False, 2), "closed": ("service: 402", False, 0)}
    faults = []
    with tempfile.TemporaryDirectory() as keep:
        for how, (end, passed, turns) in want.items():
            args = argparse.Namespace(url=f"http://127.0.0.1:{server.server_port}", model=how, key="", turns=6,
                                      budget=3.0, tokens=10**6, runs=1, parallel=1, keep=pathlib.Path(keep))
            record = run_all(args, ["add-pump"])[0]
            if not record["end"].startswith(end) or (record["passed"], record["turns"]) != (passed, turns):
                faults.append(f"{how}: {dict(record)}")
            if record["counts"] != (how not in ("dear", "closed")):
                faults.append(f"{how}: counted wrongly")
        if len(list(pathlib.Path(keep).iterdir())) != len(want):
            faults.append("a talk is missing")
    server.shutdown()
    if faults:
        sys.exit("agent runs: " + "\n".join(faults))
    print(f"agent runs: ok ({len(want)} made-up models)")


def main():
    parser = argparse.ArgumentParser(description="Lets a model do the tasks in evals/.")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--url")
    parser.add_argument("--model")
    parser.add_argument("--budget", type=float, help="the most that all runs together may cost")
    parser.add_argument("--tokens", type=int, default=20_000_000, help="the most tokens of all runs together")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--parallel", type=int, default=3)
    parser.add_argument("--turns", type=int, default=TURNS)
    parser.add_argument("--keep", type=pathlib.Path, default=TALKS)
    parser.add_argument("tasks", nargs="*", metavar="task")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    if not args.url or not args.model:
        parser.error("--url and --model")
    if args.budget is None and not local(args.url):
        parser.error("this service may cost money: say with --budget how much")
    unknown = set(args.tasks) - set(evals.tasks())
    if unknown:
        parser.error(f"no such task: {', '.join(sorted(unknown))}")
    args.key = os.environ.get("AGENT_KEY", "")
    records = run_all(args, args.tasks or evals.tasks())
    old = json.loads(RESULTS.read_text(encoding="utf-8")) if RESULTS.exists() else []
    RESULTS.write_text(json.dumps(old + records, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print(summary(records))


if __name__ == "__main__":
    main()
