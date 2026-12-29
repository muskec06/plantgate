# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** none; the user chooses from "Waits for the user"
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-29-phase-7-phase-end.md
**Completed phases:** 0, 1, 2, 3, 4, 5, 6, 7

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
| 7 | Commands | done, simulator only |
| 8 | Release 0.1 | ready; publishing waits for the user |

## Waits for the user

| Step | Question |
| --- | --- |
| [phase-6/04b-runs](steps/phase-6/04b-runs.md) | which models, which account, the most it may cost |
| [release](RELEASE.md) | the table "The owner decides": licence, private or not, where it is published, signing |
| a first real device | which one, reading only; values that are known to compare with |
| a later phase | which part of "Later" in docs/PROJECT.md §5, if any; commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### 06-phase-end — done (this push)
- What exists: the report of the phase; the table and older notes in docs/history/phase-7.md.
- Next step will use: whatever the user chooses; a new phase begins with its step files from docs/PROJECT.md §5.
- Run: `python3 scripts/progress.py`
- Open: shorten how long an open faceplate keeps the permission to command before a real device is discussed.

### 05-page — done (82b4035)
- What exists: `plantgate-command/src/serve.rs` (`serve`, for the page), `plantgate-revisions/src/door.rs` (`ask`,
  `proof`, `simulate`), `plantgate-web/src/command.rs` (carries only), `/api/command`, `/api/commands`; page
  `command.ts` (faceplate), `commandlog.ts` (#/commands), the line "Simulated plant" in every view.
- Next step will use: nothing of it; 06 closes the phase (report, history, STATUS).
- Run: `plantgate serve P --data D --simulate`, `plantgate-command allow D NAME`, `plantgate-command serve P --data D`
- Decision: D-089, D-090.
- Open: an open faceplate keeps the permission alive for up to 13 hours; only `--simulate` shows the line, not
  devices given with `--device`; only hydraulic-unit has commands, the other two got them in the browser test.

### 04d-cards — done (52c9d0c)
- What exists: `plantgate-layout/src/cards.rs` (`cards(plant, scene)`), `plantgate-svg/src/peers.rs` (bars and
  `odd`), `/api/plant` with `cards`, `side`, `history`, `/api/values?of=ID,ID`; page `cards.ts`, `normal` and
  `turnNeedle` in `faceplate.ts`; `scripts/page-picture.js` (README picture); report interim-2.
- Next step will use: `Desk` for several sessions, `commands::read`, `permit::who`; `faceplate.ts` for the
  buttons; the place of the cards is taken by an open faceplate (`rest`).
- Run: `node scripts/browser-test.js <folder>` (pictures `cards`, `field`, `cards-telephone`)
- Decision: D-088.
- Open: card and drawing can differ for up to a second.

## Tried and rejected
(none yet)
