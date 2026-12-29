# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-7/05-page
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-29-phase-7-interim-2.md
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
| [01-model](steps/phase-7/01-model.md) | done | 7827cfb |
| [02-commander](steps/phase-7/02-commander.md) | done | a20572b |
| [03-select-confirm](steps/phase-7/03-select-confirm.md) | done | f0973b3 |
| [04-audit](steps/phase-7/04-audit.md) | done | 8c600d8 |
| [04b-look](steps/phase-7/04b-look.md) | done | ac45238 |
| [04c-motion](steps/phase-7/04c-motion.md) | done | cf199b7 |
| [04d-cards](steps/phase-7/04d-cards.md) | done | 52c9d0c |
| [05-page](steps/phase-7/05-page.md) | pending | |
| [06-phase-end](steps/phase-7/06-phase-end.md) | pending | |

## Latest handoff notes

### 04d-cards — done (52c9d0c)
- What exists: `plantgate-layout/src/cards.rs` (`cards(plant, scene)`), `plantgate-svg/src/peers.rs` (bars and
  `odd`), `/api/plant` with `cards`, `side`, `history`, `/api/values?of=ID,ID`; page `cards.ts`, `normal` and
  `turnNeedle` in `faceplate.ts`; `scripts/page-picture.js` (README picture); report interim-2.
- Next step will use: `Desk` for several sessions, `commands::read`, `permit::who`; `faceplate.ts` for the
  buttons; the place of the cards is taken by an open faceplate (`rest`).
- Run: `node scripts/browser-test.js <folder>` (pictures `cards`, `field`, `cards-telephone`)
- Decision: D-088.
- Open: card and drawing can differ for up to a second.

### 04c-motion — done (cf199b7)
- What exists: `plantgate-svg/src/flow.rs` (`flows`, `Flow::is_in`), `motion.css`, `Live::flows`, `Shown::new`,
  `Live::mark_equipment` (a shelved or delayed alarm marked the equipment since 04b: mended); groups
  `g.flow` in `parts`; page `patch.ts` (keeps elements), `applyMotion` in `settings.ts`.
- Next step will use: `Plant::alarms` for the normal range, `limitsOf` and `gauge` in `faceplate.ts`, `Chart`.
- Run: `node scripts/browser-test.js <folder>` (picture `motion`)
- Decision: D-087. Measured: the browser's main thread 4.4 % with 10 movements (0.7 % without), PV screen
  with 35 inverters 2.8 %; server with 5,000 tags 1.1 % of a core (0.9 % before).
- Open: Safari jumps to a new level where it cannot glide.

### 04b-look — done (ac45238)
- What exists: new colours in `plantgate-svg/src/{light,dark,style}.css`, `web/style.css`, `playground/style.css`;
  `sign(priority, x, y)` in `plantgate-svg/src/lib.rs`, `Live::alarms` (worst priority per equipment, class
  `in-high` on its group), `web/src/mark.ts` (`mark(priority, on)`), `drawPlace` in `main.ts`.
- Next step will use: `Live::status` and `data-from`/`data-to` of a pipe for the flow; the stream sends only
  `g[data-id]` (`parts`), so pipes need an id of their own there.
- Run: `node scripts/browser-test.js <folder>` (pictures)
- Decision: D-085, D-086.

## Tried and rejected
(none yet)
