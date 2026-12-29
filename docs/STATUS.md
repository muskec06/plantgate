# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-7/01-model
**Report counter:** 1 completed steps (interim report at 4; phase report at phase end)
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
| 7 | Commands | active, simulator only |
| 8 | Release 0.1 | ready; publishing waits for the user |

## Waits for the user

| Step | Question |
| --- | --- |
| [phase-6/04b-runs](steps/phase-6/04b-runs.md) | which models, which account, the most it may cost |
| [release](RELEASE.md) | the table "The owner decides": licence, private or not, where it is published, signing |

## Phase 7 — Commands

| Step | Status | Commit |
| --- | --- | --- |
| [00-questions](steps/phase-7/00-questions.md) | done | 738f8a1 |
| [01-model](steps/phase-7/01-model.md) | pending | |
| [02-commander](steps/phase-7/02-commander.md) | pending | |
| [03-select-confirm](steps/phase-7/03-select-confirm.md) | pending | |
| [04-audit](steps/phase-7/04-audit.md) | pending | |
| [05-page](steps/phase-7/05-page.md) | pending | |
| [06-phase-end](steps/phase-7/06-phase-end.md) | pending | |

## Latest handoff notes

### 00-questions — done (738f8a1)
- What exists: the owner's answers as D-070 to D-073, and the steps 01 and 02 changed after them.
- Next step will use: `crates/plantgate-core/src/lang` (`parser.rs`, `resolve.rs`, `check.rs`),
  `docs/LANGUAGE.md`, `docs/CARD.md`.
- Run: `plantgate explain P1011` (an address used twice, the pattern for commands)
- Decision: D-070, D-071, D-072, D-073.
- Open: `plantgate-runtime --test change` failed once in check.sh; 366 runs, also under load, did not
  show it again. When it fails, keep the message: the exact times in it are the suspects.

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

## Tried and rejected
(none yet)
