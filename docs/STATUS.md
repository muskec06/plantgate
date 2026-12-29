# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** none; the user chooses from "Waits for the user"
**Report counter:** 2 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-29-phase-7-phase-end.md
**Completed phases:** 0, 1, 2, 3, 4, 5, 6, 7

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | done |
| 1 | Simulator | done |
| 2 | Layout and process screen | done |
| 3 | Runtime | done |
| 4 | Web UI | done |
| 5 | Requirements, rules, safe change | done |
| 6 | Agent tooling | done |
| 7 | Commands | done, simulator only |
| 8 | Release 0.1 | ready; publishing waits for the user |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | the table "The owner decides": licence, private or not, where it is published, signing |
| a first real device | which one, reading only; values that are known to compare with |
| a later phase | which part of "Later" in docs/PROJECT.md §5, if any; commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-6/08-hard-tasks — done (this push)
- What exists: five tasks in `evals/`; `scripts/evals.py` also compares a log, prices, words, texts and one file only.
- Next step will use: `python3 scripts/evals.py --start <task> <folder>`, then `agent-import.py <runs> <transcripts>`.
- Run: `python3 scripts/evals.py --self-test`
- Decision: D-092. 30 of 30 pass, so these do not tell the two models apart either.
- Open, found by the runs: a `use` cannot take another device address, nor one more measure or alarm, so such units are
  written out or the template is copied; `review` does not see that rated powers together exceed the range of the plant meter.

### phase-6/04b-runs — done (fa8efb0)
- What exists: `scripts/agent-import.py` (transcripts of Claude Code), `evals/RULES.md`, `results/evals.json`, README table.
- Next step will use: nothing of it; `agent-run.py` stays for services that cost money and was never tried with one.
- Run: `python3 scripts/agent-import.py <runs> <transcripts>`
- Decision: D-091. The brief of build-hydraulic-unit now names the commands; its two earlier runs were made again.
- Open: 53 of 53 pass, so the tasks are too easy to compare models; other makers and small models are not measured;
  the agents saw CLAUDE.md of this repository.

### 06-phase-end — done (this push)
- What exists: the report of the phase; the table and older notes in docs/history/phase-7.md.
- Next step will use: whatever the user chooses; a new phase begins with its step files from docs/PROJECT.md §5.
- Run: `python3 scripts/progress.py`
- Open: shorten how long an open faceplate keeps the permission to command before a real device is discussed.

## Tried and rejected
(none yet)
