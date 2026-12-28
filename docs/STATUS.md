# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-6/07-phase-7-plan
**Report counter:** 2 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-6-interim.md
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
| [01-mcp](steps/phase-6/01-mcp.md) | done | e1e4660 |
| [02-language-card](steps/phase-6/02-language-card.md) | done | 67c00d1 |
| [03-tasks](steps/phase-6/03-tasks.md) | done | f3aa25b |
| [04a-runner](steps/phase-6/04a-runner.md) | done | cb0f974 |
| [04b-runs](steps/phase-6/04b-runs.md) | waits for the user: models, account, budget | |
| [05-benchmark](steps/phase-6/05-benchmark.md) | done | c5e16a1 |
| [06-playground](steps/phase-6/06-playground.md) | done | 3bcefa8 |
| [07-phase-7-plan](steps/phase-6/07-phase-7-plan.md) | pending | |

## Latest handoff notes

### 06-playground — done (3bcefa8)
- What exists: `crates/plantgate-playground` (`Bench`), `playground/`, `scripts/playground.sh`
  → `target/playground` (862 kB, 313 kB compressed), a browser test for it, both in CI.
- Next step will use: docs/PROJECT.md §5 phase 7, D-010.
- Run: `bash scripts/playground.sh && python3 -m http.server -d target/playground`
- Decision: D-061.
- Open: publishing waits for the user; the screens are in the language the plant is written in.

### 05-benchmark — done (c5e16a1)
- What exists: `scripts/size.py` → `results/size.json` (checked by check.sh), a table in the README.
- Next step will use: `plantgate_core::lang::compile`, `plantgate_layout::screens`,
  `plantgate_svg::svg`, `plantgate_sim::Simulation`.
- Run: `python3 scripts/size.py`
- Decision: the smaller number (equal units once) comes first; no other product is named.

### 04a-runner — done (cb0f974)
- What exists: `scripts/agent-run.py` (`one_run`, `Purse`, `Hands`, `--self-test` in check.sh).
- Next step will use: `plantgate {tags,alarms} --csv`, `render`, `readme-numbers.py`.
- Run: `python3 scripts/agent-run.py --self-test`
- Decision: D-060. Step 04 is split; 04b waits for the user: which models, which account, how much.
- Open: no real service was asked; the format was read in the documents of OpenRouter only.

## Tried and rejected
(none yet)
