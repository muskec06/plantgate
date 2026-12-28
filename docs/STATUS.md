# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-6/01-mcp
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-5-phase-end.md
**Completed phases:** 0, 1, 2, 3, 4, 5

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | done |
| 1 | Simulator | done |
| 2 | Layout and process screen | done |
| 3 | Runtime | done |
| 4 | Web UI | done |
| 5 | Requirements, rules, safe change | done |
| 6 | Agent tooling | active |
| 7 | Commands | planned |
| 8 | Release 0.1 | planned |

## Phase 6 — Agent tooling

| Step | Status | Commit |
| --- | --- | --- |
| [01-mcp](steps/phase-6/01-mcp.md) | pending | |
| [02-language-card](steps/phase-6/02-language-card.md) | pending | |
| [03-tasks](steps/phase-6/03-tasks.md) | pending | |
| [04-runs](steps/phase-6/04-runs.md) | pending | |
| [05-benchmark](steps/phase-6/05-benchmark.md) | pending | |
| [06-playground](steps/phase-6/06-playground.md) | pending | |
| [07-phase-7-plan](steps/phase-6/07-phase-7-plan.md) | pending | |

## Latest handoff notes

### 06-phase-6-plan — done (c0d0a6c)
- What exists: docs/steps/phase-6/01–07, phase-end report, load measured again.
- Next step will use: `Checked` and the commands in `plantgate-cli/src/main.rs`, `Server` (remote.rs).
- Run: `python3 scripts/progress.py`
- Decision: an agent never applies a change; there will be no tool for it (phase-6/01).
- Open for the user: models, account and budget for the recorded runs (phase-6/04); signatures.

### 05-revisions — done (8b7f15f)
- What exists: `plantgate revisions <data>`, `history <data> --check`, `plan --data <data> 2 3`,
  `/api/plan?old=&new=`, `web/src/revisions.ts`, `history::check`, `Record::Before`.
- Next step will use: only docs (phase 6 plan, phase-end report).
- Run: `cargo run -q -p plantgate-cli -- revisions <data folder>`
- Decision: D-055. Revisions are shown to every role, not to admins only.
- Open for the user: are signatures with a key wanted, and who would guard the key?

### 04-apply — done (d48e6bf)
- What exists: `plantgate apply`, `Runtime::change`, `Store::hand_over`, `Collector::change`,
  `Engine::go_on`, `plantgate-web/src/apply.rs` (`Prepare`), `serve.rs` (`Lab`), crate `plantgate-revisions`.
- Next step will use: `plantgate_revisions::{numbers,read}` (`before` holds the hash), `/api/revisions`.
- Run: `plantgate apply <new> --server 127.0.0.1:8420 --user ada --reason why`
- Decision: D-053, D-054. 5000 tags, 20 changes in 50 s: 400 of 400 scans, none late.
- Open: `--back` twice comes back to where it was; a simulated plant runs its past again (`Lab`).

## Tried and rejected
(none yet)
