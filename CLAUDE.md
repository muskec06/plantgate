# stationowl — Claude Code rules

stationowl turns a plant written as a short text model (`.plant`) into a working monitoring and
control system: process screens, tags, alarms, a simulator and checks are derived from the model,
and one binary collects live data and serves the web UI. Goal: an engineer or an AI agent builds
and changes a plant's SCADA with few tokens and verifiable results. Details: docs/PROJECT.md
(never read end to end, see below).

## Core rules
- The plant model is the single source of truth (D-002). Screens, tag lists, alarm lists,
  simulator setups and reports are outputs; nothing is edited in an output and nothing is
  defined twice.
- `stationowl-core` has zero external dependencies (D-003). Protocol stacks, storage and every
  external tool sit behind their own adapter crate.
- Semantic, not geometric: equipment, connections, measures and alarms are written; the layout
  engine places symbols and pipes. A feature that makes the author type pixel coordinates is a
  design smell (D-005).
- Output is deterministic: same input, byte-identical output. Ids are stable paths such as
  `HPU/P1` and `HPU/PT1` (D-011). The clock is read only where a device, the network or the disk is
  waited for; everything else takes the time as an argument, and `clippy.toml` refuses the rest (D-098).
- Every diagnostic is short and located: `file:line:col severity CODE message` plus an optional
  one-line `hint:` (D-006). Everything an agent reads prints a summary by default.
- Simulator first: every feature works against the built-in simulator. Tests run only in this
  session's container or in GitHub Actions; never design a step that needs a real device or the
  user's computer (D-007).
- Safety (D-010): monitoring comes first. Commands to devices exist only from phase 7, in a
  separate process with its own permission, and against the simulator until the user decides
  otherwise. Protection and interlocks stay in the PLC or the device. No claim of safety or
  standards certification anywhere in the repo.
- Independent core (D-012): the owner's other repositories (specdesk, glidepane, tinythree,
  edgeslot, sunowl) are never dependencies of the core. Exports to them are optional adapter
  crates in later phases.
- Examples use generic names. No real plant names, operator names, logos or screenshots of
  third-party systems in the repo (D-013).
- Honest claims only: README numbers come from a script in this repo.
- No secrets in the repo. No large binaries in git.

## Tools (D-001)
- Rust stable, edition 2024, cargo workspace: `crates/stationowl-core` (model),
  `stationowl-sim`, `stationowl-modbus`, `stationowl-mqtt`, `stationowl-layout`,
  `stationowl-svg`, `stationowl-energy` (amounts from readings), `stationowl-figures` (what a day was like), `stationowl-service` (what is used up of a service), `stationowl-runtime` (collector, alarms, history), `stationowl-web` (HTTP), `stationowl-users`, `stationowl-revisions` (applied models), `stationowl-backup`,
  `stationowl-mcp` (protocol for agents), `stationowl-command` (the only program that can write, to the simulator), `stationowl-playground` (WebAssembly for `playground/`),
  (names, roles, sessions),
  `stationowl-cli` (binary `stationowl`).
  New areas get their own crate as phases add them.
- rustfmt, clippy with `-D warnings`, `cargo test`. Golden tests are plain text files under
  `tests/golden/`.
- The web UI (from phase 4) is TypeScript and SVG, built to static files embedded in the binary;
  no Node at runtime (D-009).

## Commands
- `bash scripts/setup.sh` — start of every session (the container is temporary)
- `bash scripts/check.sh` — fmt + clippy + tests + examples + licence headers, summaries only
- `bash scripts/web.sh` — compiles `web/src` to the committed `web/dist` after every change there
- `cargo build -q && bash scripts/playground.sh && node scripts/browser-test.js [folder]` — the page in a browser, with pictures
- `bash scripts/package.sh` — the archive to install in `target/package` (tried by `scripts/package-test.sh`)
- `bash scripts/image.sh` — a container image of the package, tried (needs Docker)
- `python3 scripts/guide-test.py [--update]` — does what `docs/guide` says; `python3 scripts/site.py` — the pages in `target/site`
- `python3 scripts/modbus-test.py` — Modbus against pymodbus (needs `pip install pymodbus==3.17.0` in a venv; runs in CI); `python3 scripts/mqtt-test.py` — MQTT against amqtt (`amqtt==0.12.2`, likewise)
- `python3 scripts/device-test.py` — against a simulated meter with the manners of real devices (`tests/device`); part of check.sh
- `bash scripts/playground.sh` — the playground as static files in `target/playground`
- `python3 scripts/evals.py --list | --start <task> <folder> | <task> <folder>` — tasks for agents, examined
- `cargo run -q -p stationowl-cli -- --help`
- `python3 scripts/progress.py` — progress summary (raw data for reports)

## Session routine

### Reading order (only these)
1. docs/STATUS.md — next step and the last handoff notes
2. docs/DECISIONS.md — lasting decisions
3. docs/steps/<phase>/<NN>-*.md — the step
4. Files named in the handoff note and the files you will touch
Do not read docs/PROJECT.md end to end; grep the section you need. Do not scan the whole repo.

### One step
- One step per session. Do not touch the step's "Out of scope".
- Too big for one session: split the step file into NNa/NNb, add both to STATUS, do only NNa.
- When unsure, pick the most reasonable option, write it in the handoff note and continue.
  A choice with lasting effect also goes to DECISIONS.md.
- Stop and ask only for product, cost, licence, safety-scope or external-service decisions
  (accounts, paid APIs, publishing packages, commands to real devices).

### Token discipline
- Read files in a targeted way (grep, line ranges); do not re-read a file.
- Run commands quietly; write long output to /tmp and read only the last lines or the errors.
- Never read Cargo.lock, LICENSE, target/ or generated screens; use `stationowl stats`, `wc`
  or `grep -c`.
- Final message to the user: at most 10 lines, Turkish: what was done, test status, commit
  hash, next step. Do not repeat code or file contents.

### main is always green
- Push to main only when `bash scripts/check.sh` is clean. No pull requests.
- Step done: check → commit → `git push origin main` → look at the CI result.

### Unfinished step
Before stopping because the context is nearly full or a problem cannot be solved:
- Green: commit + push main; mark the step "partial" in STATUS.
- Red: commit + push to `wip/<step>`; on main update only STATUS ("partial, code on wip/<step>").
- In both cases write a "Left" list in the handoff note.

### Handoff note (after every step, in STATUS.md, at most 8 lines)
```
### <step> — done|partial (<commit-hash>)
- What exists: <file/module> (<key function/type>), ...
- Next step will use: <interface/signature>
- Run: <one command>
- Decision: <if any; lasting ones also in DECISIONS.md>
- Open: <if any>
- Left: <only for a partial step>
```

### STATUS.md upkeep
- STATUS keeps only the phase table, the current phase's step table, the LAST 3 handoff notes
  and "Tried and rejected" (max 5 lines: what did not work + why).
- Older handoff notes move to docs/history/<phase>.md; a finished phase's step table too.
- The last step of every phase is the "next phase plan": it writes docs/steps/<next-phase>/
  step files from docs/PROJECT.md §5 and sets up the STATUS table.

### DECISIONS.md
- One line each: `D-NNN | date | step | decision | reason`.
- A changed decision is not deleted; "→ changed by D-MMM" is appended.
- Over 60 lines: move changed decisions to docs/history/decisions-archive.md.

### Reports
- At every phase end (required), after every 4 completed steps, or when the user asks for "rapor".
- docs/reports/YYYY-MM-DD-<phase>-<interim|phase-end>.md, at most 40 lines, in the
  docs/reports/TEMPLATE.md format. The report is part of the step that triggers it, same push.

### External tools (D-003, D-015)
- Before adding a dependency: its licence must be MIT, BSD, Apache-2.0, ISC, Zlib or MPL-2.0
  (no GPL, LGPL or AGPL code: the product is proprietary), it must work offline, and it needs a
  DECISIONS.md line that names the fallback if it breaks.
- Versions are pinned (Cargo.lock is committed). Upgrades are their own step and must keep the
  golden outputs identical or explain every difference.

### Language
- Everything in the repo is English: code, comments, commits, docs, STATUS, handoff notes,
  decisions, step files and reports (D-008). Chat with the user is Turkish.
- The product UI is English and Turkish (D-016).

### Licence header
- Every source file starts with `// Copyright (C) 2026 Mustafa Keceli. All rights reserved.`
  and `// Proprietary: see LICENSE.` (`#` comments in scripts). The repository is proprietary
  and public only so that GitHub Actions can run; it will be made private (D-004).

## Current phase
Phase 14 (maintenance by use and time) is planned; phases 0 to 13 are worked off. Commands (phase 7) go only to the simulator (D-070 to D-073).
What is left waits for the user: docs/STATUS.md "Waits for the user" and docs/RELEASE.md.
