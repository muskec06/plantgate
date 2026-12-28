# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-0/01-model-core
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
**Last report:** none
**Completed phases:** none

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | active |
| 1 | Simulator | planned |
| 2 | Layout and process screen | planned |
| 3 | Runtime (collector, tags, alarms, history, stream) | planned |
| 4 | Web UI | planned |
| 5 | Requirements, rules, safe change | planned |
| 6 | Agent tooling | planned |
| 7 | Commands | planned |
| 8 | Release 0.1 | planned |

## Phase 0 — Foundation

| Step | Status | Commit |
| --- | --- | --- |
| [01-model-core](steps/phase-0/01-model-core.md) | pending | |
| [02-language-v0](steps/phase-0/02-language-v0.md) | pending | |
| [03-resolve-and-check](steps/phase-0/03-resolve-and-check.md) | pending | |
| [04-example-plants](steps/phase-0/04-example-plants.md) | pending | |
| [05-phase-1-plan](steps/phase-0/05-phase-1-plan.md) | pending | |

## Latest handoff notes

### skeleton — done
- What exists: workspace with `crates/plantgate-core` (empty `lib.rs`, `VERSION`) and
  `crates/plantgate-cli` (binary `plantgate`, `--version`, `--help`); scripts/setup.sh,
  check.sh, progress.py; CI workflow `ci`.
- Next step will use: `plantgate_core` as the home of the model types.
- Run: `bash scripts/check.sh`

## Tried and rejected
(none yet)
