# Phase 5 — Requirements, rules, safe change — history

## Steps

| Step | Status | Commit |
| --- | --- | --- |
| [00-network](../steps/phase-5/00-network.md) | done | D-052: loopback only, nothing to build |
| [01-rules](../steps/phase-5/01-rules.md) | done | 2f599ac |
| [02-requirements](../steps/phase-5/02-requirements.md) | done | 812d74e |
| [03a-plan](../steps/phase-5/03a-plan.md) | done | 3c1c030 |
| [03b-plan-running](../steps/phase-5/03b-plan-running.md) | done | f439e6c |
| [04-apply](../steps/phase-5/04-apply.md) | done | d48e6bf |
| [05-revisions](../steps/phase-5/05-revisions.md) | done | 8b7f15f |
| [06-phase-6-plan](../steps/phase-5/06-phase-6-plan.md) | done | c0d0a6c |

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

### 03a-plan — done (3c1c030)
- What exists: `plantgate plan <old> <new> [--all]`, `model/diff.rs` (`diff` → `Difference`),
  `plantgate-cli/src/plan.rs`, `Checked` (main.rs), `verify::unmet`.
- Next step will use: `diff`, `/api/plant`, `/api/alarms`; the server does not hand out its model yet.
- Run: `cargo run -q -p plantgate-cli -- plan examples/hydraulic-unit <changed folder>`
- Decision: D-051. Step 03 is split; the running server is 03b.
- Open: a list of screens whose picture changes; the interim report is due after step 03b.

### 03b-plan-running — done (f439e6c)
- What exists: `plan <new> --server <address> [--user]`, `plan --csv`, changed screens,
  `plantgate-cli/src/remote.rs` (`Running::ask`), `GET /api/model`, `/api/alarms?format=csv`.
- Next step will use: `Server` in remote.rs (sign-in, post), `Site.model`, `Files::joined`, `diff`.
- Run: `plantgate plan <new> --server 127.0.0.1:8420`
- Decision: D-052 (the user): loopback and tunnel only; step 00 is closed with it.
- Open: `Site` and `Runtime` hold one plant for good; step 04 must make both exchangeable.

### 04-apply — done (d48e6bf)
- What exists: `plantgate apply`, `Runtime::change`, `Store::hand_over`, `Collector::change`,
  `Engine::go_on`, `plantgate-web/src/apply.rs` (`Prepare`), `serve.rs` (`Lab`), crate `plantgate-revisions`.
- Next step will use: `plantgate_revisions::{numbers,read}` (`before` holds the hash), `/api/revisions`.
- Run: `plantgate apply <new> --server 127.0.0.1:8420 --user ada --reason why`
- Decision: D-053, D-054. 5000 tags, 20 changes in 50 s: 400 of 400 scans, none late.
- Open: `--back` twice comes back to where it was; a simulated plant runs its past again (`Lab`).

### 05-revisions — done (8b7f15f)
- What exists: `plantgate revisions <data>`, `history <data> --check`, `plan --data <data> 2 3`,
  `/api/plan?old=&new=`, `web/src/revisions.ts`, `history::check`, `Record::Before`.
- Next step will use: only docs (phase 6 plan, phase-end report).
- Run: `cargo run -q -p plantgate-cli -- revisions <data folder>`
- Decision: D-055. Revisions are shown to every role, not to admins only.
- Open for the user: are signatures with a key wanted, and who would guard the key?

### 06-phase-6-plan — done (c0d0a6c)
- What exists: docs/steps/phase-6/01–07, phase-end report, load measured again.
- Next step will use: `Checked` and the commands in `plantgate-cli/src/main.rs`, `Server` (remote.rs).
- Run: `python3 scripts/progress.py`
- Decision: an agent never applies a change; there will be no tool for it (phase-6/01).
- Open for the user: models, account and budget for the recorded runs (phase-6/04); signatures.
