# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-5/03b-plan-running
**Report counter:** 3 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-5-interim.md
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
| [00-network](steps/phase-5/00-network.md) | done | D-052: loopback only, nothing to build |
| [01-rules](steps/phase-5/01-rules.md) | done | 2f599ac |
| [02-requirements](steps/phase-5/02-requirements.md) | done | 812d74e |
| [03a-plan](steps/phase-5/03a-plan.md) | done | 3c1c030 |
| [03b-plan-running](steps/phase-5/03b-plan-running.md) | pending | |
| [04-apply](steps/phase-5/04-apply.md) | pending | |
| [05-revisions](steps/phase-5/05-revisions.md) | pending | |
| [06-phase-6-plan](steps/phase-5/06-phase-6-plan.md) | pending | |

## Latest handoff notes

### 03a-plan — done (3c1c030)
- What exists: `plantgate plan <old> <new> [--all]`, `model/diff.rs` (`diff` → `Difference`),
  `plantgate-cli/src/plan.rs`, `Checked` (main.rs), `verify::unmet`.
- Next step will use: `diff`, `/api/plant`, `/api/alarms`; the server does not hand out its model yet.
- Run: `cargo run -q -p plantgate-cli -- plan examples/hydraulic-unit <changed folder>`
- Decision: D-051. Step 03 is split; the running server is 03b.
- Open: a list of screens whose picture changes; the interim report is due after step 03b.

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

## Tried and rejected
(none yet)
