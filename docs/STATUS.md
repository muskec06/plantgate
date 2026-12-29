# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** none; the user chooses from "Waits for the user"
**Report counter:** 1 completed steps (interim report at 4; phase report at phase end)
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

### phase-6/04b-runs — done (this push)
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

### 05-page — done (82b4035)
- What exists: `plantgate-command/src/serve.rs` (`serve`, for the page), `plantgate-revisions/src/door.rs` (`ask`,
  `proof`, `simulate`), `plantgate-web/src/command.rs` (carries only), `/api/command`, `/api/commands`; page
  `command.ts` (faceplate), `commandlog.ts` (#/commands), the line "Simulated plant" in every view.
- Next step will use: nothing of it; 06 closes the phase (report, history, STATUS).
- Run: `plantgate serve P --data D --simulate`, `plantgate-command allow D NAME`, `plantgate-command serve P --data D`
- Decision: D-089, D-090.
- Open: an open faceplate keeps the permission alive for up to 13 hours; only `--simulate` shows the line, not
  devices given with `--device`; only hydraulic-unit has commands, the other two got them in the browser test.

## Tried and rejected
(none yet)
