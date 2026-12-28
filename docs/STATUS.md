# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-5/05-revisions
**Report counter:** 1 completed steps (interim report at 4; phase report at phase end)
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
| [03b-plan-running](steps/phase-5/03b-plan-running.md) | done | f439e6c |
| [04-apply](steps/phase-5/04-apply.md) | done | d48e6bf |
| [05-revisions](steps/phase-5/05-revisions.md) | pending | |
| [06-phase-6-plan](steps/phase-5/06-phase-6-plan.md) | pending | |

## Latest handoff notes

### 04-apply — done (d48e6bf)
- What exists: `plantgate apply`, `Runtime::change`, `Store::hand_over`, `Collector::change`,
  `Engine::go_on`, `plantgate-web/src/apply.rs` (`Prepare`), `serve.rs` (`Lab`), crate `plantgate-revisions`.
- Next step will use: `plantgate_revisions::{numbers,read}` (`before` holds the hash), `/api/revisions`.
- Run: `plantgate apply <new> --server 127.0.0.1:8420 --user ada --reason why`
- Decision: D-053, D-054. 5000 tags, 20 changes in 50 s: 400 of 400 scans, none late.
- Open: `--back` twice comes back to where it was; a simulated plant runs its past again (`Lab`).

### 03b-plan-running — done (f439e6c)
- What exists: `plan <new> --server <address> [--user]`, `plan --csv`, changed screens,
  `plantgate-cli/src/remote.rs` (`Running::ask`), `GET /api/model`, `/api/alarms?format=csv`.
- Next step will use: `Server` in remote.rs (sign-in, post), `Site.model`, `Files::joined`, `diff`.
- Run: `plantgate plan <new> --server 127.0.0.1:8420`
- Decision: D-052 (the user): loopback and tunnel only; step 00 is closed with it.
- Open: `Site` and `Runtime` hold one plant for good; step 04 must make both exchangeable.

### 03a-plan — done (3c1c030)
- What exists: `plantgate plan <old> <new> [--all]`, `model/diff.rs` (`diff` → `Difference`),
  `plantgate-cli/src/plan.rs`, `Checked` (main.rs), `verify::unmet`.
- Next step will use: `diff`, `/api/plant`, `/api/alarms`; the server does not hand out its model yet.
- Run: `cargo run -q -p plantgate-cli -- plan examples/hydraulic-unit <changed folder>`
- Decision: D-051. Step 03 is split; the running server is 03b.
- Open: a list of screens whose picture changes; the interim report is due after step 03b.

## Tried and rejected
(none yet)
