# phase-5 — history

## Handoff notes

### 01-rules — done (2f599ac)
- What exists: `plantgate review`, `lang/review.rs` (`review(plant, origins, screens)`, R1001–R1010),
  `Plant::allowed`, `allow RULE [on IDS] "reason"`; check.sh reviews every example.
- Next step will use: `lang/scenario.rs`, `plantgate-cli/src/sim.rs` (`read_scenario`), `Cursor`.
- Run: `cargo run -q -p plantgate-cli -- review examples/hydraulic-unit`
- Decision: D-049. The examples got deadbands, reasons and one lower priority from their findings.
- Open: alarm floods from one cause moved to step 02; thresholds deserve the user's opinion.

### 02-requirements — done (812d74e)
- What exists: `plantgate verify [--csv]`, `lang/requirement.rs` (`Requirement`, `What`),
  `scenario::body`, `raise`, `plantgate-cli/src/verify.rs`, examples/hydraulic-unit/plant.req.
- Next step will use: `Plant` lists by id, `review`, `verify::{faults,in_parallel}`, `Origins`.
- Run: `cargo run -q -p plantgate-cli -- verify examples/hydraulic-unit`
- Decision: D-050; more than ten alarms within a minute count against a requirement.
- Open: only the hydraulic unit has requirements; no "not testable" yet, such a text has no place.
