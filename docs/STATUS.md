# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-6/04-runs
**Report counter:** 3 completed steps (interim report at 4; phase report at phase end)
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
| [01-mcp](steps/phase-6/01-mcp.md) | done | e1e4660 |
| [02-language-card](steps/phase-6/02-language-card.md) | done | 67c00d1 |
| [03-tasks](steps/phase-6/03-tasks.md) | done | f3aa25b |
| [04a-runner](steps/phase-6/04a-runner.md) | pending | |
| [04b-runs](steps/phase-6/04b-runs.md) | waits for the user: models, account, budget | |
| [05-benchmark](steps/phase-6/05-benchmark.md) | pending | |
| [06-playground](steps/phase-6/06-playground.md) | pending | |
| [07-phase-7-plan](steps/phase-6/07-phase-7-plan.md) | pending | |

## Latest handoff notes

### 03-tasks — done (f3aa25b)
- What exists: `evals/` (nine tasks: brief.md, exam.json, exam.req), `scripts/evals.py`
  (`examine`, `--start`, `--self-test` in check.sh); 39 answers are examined in 4 s.
- Next step will use: `evals.examine(task, folder)`, `plantgate mcp`, `plantgate card`.
- Run: `python3 scripts/evals.py --start add-pump /tmp/x && python3 scripts/evals.py add-pump /tmp/x`
- Decision: D-059.
- Open: no agent has tried the briefs yet, so one may still leave out something that is examined.

### 02-language-card — done (67c00d1)
- What exists: docs/CARD.md, `plantgate card`, the tool `card`, `plantgate-cli/tests/card.rs`.
- Next step will use: `plantgate verify --csv`, `review`, `tags --csv`, `alarms --csv`, `card`.
- Run: `cargo run -q -p plantgate-cli -- card`
- Decision: D-058. Tokens are not told: they differ between models; the README has words and bytes.
- Open: whether an agent writes a correct plant with it is measured in step 04.

### 01-mcp — done (e1e4660)
- What exists: `plantgate mcp <folder> [--server]`, crate `plantgate-mcp` (`Server::serve`, `Tool`,
  `Json`), `plantgate-cli/src/mcp.rs` (`TOOLS`, `RUNNING`, `Reach::place`), tests/mcp.rs.
- Next step will use: `TOOLS` (one more: `card`), docs/LANGUAGE.md, the words in `plantgate-core/src/lang`.
- Run: `plantgate mcp examples` as the command of a client.
- Decision: D-056, D-057. Tried once by hand with the official JavaScript clients 1.32.3 and 2.6.0
  over all three revisions; they are not part of the tests. The list of tools has 4.4 kB.

## Tried and rejected
(none yet)
