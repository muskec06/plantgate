# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-8/06-release
**Report counter:** 2 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-8-interim.md
**Completed phases:** 0, 1, 2, 3, 4, 5, 6

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | done |
| 1 | Simulator | done |
| 2 | Layout and process screen | done |
| 3 | Runtime | done |
| 4 | Web UI | done |
| 5 | Requirements, rules, safe change | done |
| 6 | Agent tooling | done, but for 04b |
| 7 | Commands | waits for the user |
| 8 | Release 0.1 | active |

## Waits for the user

| Step | Question |
| --- | --- |
| [phase-6/04b-runs](steps/phase-6/04b-runs.md) | which models, which account, the most it may cost |
| [phase-7/00-questions](steps/phase-7/00-questions.md) | the scope of commands; the steps after it are planned |

## Phase 8 — Release 0.1

| Step | Status | Commit |
| --- | --- | --- |
| [01-backup](steps/phase-8/01-backup.md) | done | cfaeb7a |
| [02-package](steps/phase-8/02-package.md) | done | e83d68d |
| [03-docker](steps/phase-8/03-docker.md) | done | 400f6f9 |
| [04-docs-site](steps/phase-8/04-docs-site.md) | done | ff73540 |
| [05-upgrade](steps/phase-8/05-upgrade.md) | done | 3a2684b |
| [05b-other-modbus](steps/phase-8/05b-other-modbus.md) | done | eb196a7 |
| [05c-newcomer](steps/phase-8/05c-newcomer.md) | pending | |
| [06-release](steps/phase-8/06-release.md) | pending | |

## Latest handoff notes

### 05b-other-modbus — done (75b3d46)
- What exists: `scripts/modbus-test.py` (18 values of every type and area from a pymodbus server, its
  client against our devices, writes refused), in CI; no mistake was found. Also
  `plantgate-playground/tests/damaged.rs`: 300 damaged texts in every check, 24,000 tried once.
- Next step will use: `docs/RELEASE.md`, `scripts/load-test.py --seconds 1500` (soak-test.json).
- Run: `DAMAGED=12000 cargo test -p plantgate-playground --test damaged`
- Decision: D-068.

### 05-upgrade — done (3a2684b)
- What exists: `plantgate_revisions::format` (`known`, `mark`), asked for in main.rs before every
  command with a data folder; `tests/kept/data-1` and `kept.rs`.
- Next step will use: STATUS "Waits for the user", LICENSE, `results/`.
- Run: `cargo test -p plantgate-cli --test kept`
- Decision: D-067.
- Open: there is one version only, so no change from one to the next was ever made.

### 04-docs-site — done (ff73540)
- What exists: `docs/guide` (seven pages), `scripts/guide-test.py` (runs 30 commands and compares),
  `scripts/site.py` → `target/site`, all in check.sh.
- Next step will use: data folder as in `crates/plantgate-backup/src/lib.rs` (`is_ours`).
- Run: `python3 scripts/guide-test.py --update && python3 scripts/site.py`
- Decision: D-066.
- Open: the pages are English only; publishing waits for the user.

## Tried and rejected
(none yet)
