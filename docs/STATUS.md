# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** none: every step left waits for the user (see below)
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-8-phase-end.md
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
| 8 | Release 0.1 | ready; publishing waits for the user |

## Waits for the user

| Step | Question |
| --- | --- |
| [phase-6/04b-runs](steps/phase-6/04b-runs.md) | which models, which account, the most it may cost |
| [phase-7/00-questions](steps/phase-7/00-questions.md) | the scope of commands; the steps after it are planned |
| [release](RELEASE.md) | the table "The owner decides": licence, private or not, where it is published, signing |

## Phase 8 — Release 0.1

| Step | Status | Commit |
| --- | --- | --- |
| [01-backup](steps/phase-8/01-backup.md) | done | cfaeb7a |
| [02-package](steps/phase-8/02-package.md) | done | e83d68d |
| [03-docker](steps/phase-8/03-docker.md) | done | 400f6f9 |
| [04-docs-site](steps/phase-8/04-docs-site.md) | done | ff73540 |
| [05-upgrade](steps/phase-8/05-upgrade.md) | done | 3a2684b |
| [05b-other-modbus](steps/phase-8/05b-other-modbus.md) | done | eb196a7 |
| [05c-newcomer](steps/phase-8/05c-newcomer.md) | done | 3aafad0 |
| [06-release](steps/phase-8/06-release.md) | done | 992963d |

## Latest handoff notes

### 06-release — done (992963d)
- What exists: `docs/RELEASE.md` (ready, missing, what the owner decides, what to do on the day, draft
  notes), README numbers with 25 minutes of load, the phase-end report; tests in three browsers.
- Next step will use: the answers in `docs/steps/phase-7/00-questions.md`, then `phase-7/01`.
- Run: `BROWSER=webkit node scripts/browser-test.js` (where that browser is installed)
- Decision: the version stays 0.0.1 until the owner says so; nothing is published.

### 05c-newcomer — done (3aafad0)
- What exists: R1011 (`lang/review.rs`, `simulated`), P2006 (`sim::Report::trips`, `verify.rs`), the
  documents where a newcomer stumbled, `BROWSER=firefox|webkit` for `scripts/browser-test.js`; found
  on the way: Escape did not always close a faceplate, the address was written at every mouse move.
- Next step will use: docs/RELEASE.md, results/soak-test.json.
- Run: `cargo build -q && node scripts/browser-test.js`
- Decision: D-069.

### 05b-other-modbus — done (eb196a7)
- What exists: `scripts/modbus-test.py` (18 values of every type and area from a pymodbus server, its
  client against our devices, writes refused), in CI; no mistake was found. Also
  `plantgate-playground/tests/damaged.rs`: 300 damaged texts in every check, 24,000 tried once.
- Next step will use: `docs/RELEASE.md`, `scripts/load-test.py --seconds 1500` (soak-test.json).
- Run: `DAMAGED=12000 cargo test -p plantgate-playground --test damaged`
- Decision: D-068.

## Tried and rejected
(none yet)
