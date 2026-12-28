# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-5/03-plan
**Report counter:** 2 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-4-phase-end.md
**Completed phases:** 0, 1, 2, 3, 4

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | done |
| 1 | Simulator | done |
| 2 | Layout and process screen | done |
| 3 | Runtime | done |
| 4 | Web UI | done |
| 5 | Requirements, rules, safe change | active |
| 6 | Agent tooling | planned |
| 7 | Commands | planned |
| 8 | Release 0.1 | planned |

## Phase 5 — Requirements, rules, safe change

| Step | Status | Commit |
| --- | --- | --- |
| [00-network](steps/phase-5/00-network.md) | pending: needs the user's answer | |
| [01-rules](steps/phase-5/01-rules.md) | done | 2f599ac |
| [02-requirements](steps/phase-5/02-requirements.md) | done | 812d74e |
| [03a-plan](steps/phase-5/03a-plan.md) | pending | |
| [03b-plan-running](steps/phase-5/03b-plan-running.md) | pending | |
| [04-apply](steps/phase-5/04-apply.md) | pending | |
| [05-revisions](steps/phase-5/05-revisions.md) | pending | |
| [06-phase-6-plan](steps/phase-5/06-phase-6-plan.md) | pending | |

## Latest handoff notes

### 02-requirements — done (812d74e)
- What exists: `plantgate verify [--csv]`, `lang/requirement.rs` (`Requirement`, `What`),
  `scenario::body`, `raise`, `plantgate-cli/src/verify.rs`, examples/hydraulic-unit/plant.req.
- Next step will use: `Plant` lists by id, `review`, `verify::{faults,in_parallel}`, `Origins`.
- Run: `cargo run -q -p plantgate-cli -- verify examples/hydraulic-unit`
- Decision: D-050; more than ten alarms within a minute count against a requirement.
- Open: only the hydraulic unit has requirements; no "not testable" yet, such a text has no place.

### 01-rules — done (2f599ac)
- What exists: `plantgate review`, `lang/review.rs` (`review(plant, origins, screens)`, R1001–R1010),
  `Plant::allowed`, `allow RULE [on IDS] "reason"`; check.sh reviews every example.
- Next step will use: `lang/scenario.rs`, `plantgate-cli/src/sim.rs` (`read_scenario`), `Cursor`.
- Run: `cargo run -q -p plantgate-cli -- review examples/hydraulic-unit`
- Decision: D-049. The examples got deadbands, reasons and one lower priority from their findings.
- Open: alarm floods from one cause moved to step 02; thresholds deserve the user's opinion.

### 07-phase-5-plan — done (1a544b6)
- What exists: docs/steps/phase-5/00–06, docs/reports/2026-12-28-phase-4-phase-end.md.
- Next step will use: `lang::{compile,Origins,Diagnostic}`, `lang/codes.rs`, `layout::quality`.
- Run: `bash scripts/check.sh`
- Decision: 06b moved to phase-5/00 and waits for the user; the hash for unknown names is made
  only when somebody signs in (it had doubled the memory at the start).
- Open: the answer to phase-5/00; start with 01 without it.

## Tried and rejected
(none yet)
