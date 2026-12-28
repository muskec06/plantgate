# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-4/04-faceplates-trends
**Report counter:** 3 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-3-phase-end.md
**Completed phases:** 0, 1, 2, 3

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | done |
| 1 | Simulator | done |
| 2 | Layout and process screen | done |
| 3 | Runtime | done |
| 4 | Web UI | active |
| 5 | Requirements, rules, safe change | planned |
| 6 | Agent tooling | planned |
| 7 | Commands | planned |
| 8 | Release 0.1 | planned |

## Phase 4 — Web UI

| Step | Status | Commit |
| --- | --- | --- |
| [01-shell](steps/phase-4/01-shell.md) | done | 1aec422 |
| [02-live-screens](steps/phase-4/02-live-screens.md) | done | 80f77a7 |
| [03-alarms](steps/phase-4/03-alarms.md) | done | 6d6ad88 |
| [04-faceplates-trends](steps/phase-4/04-faceplates-trends.md) | pending | |
| [05-languages](steps/phase-4/05-languages.md) | pending | |
| [06-sign-in](steps/phase-4/06-sign-in.md) | pending | |
| [07-phase-5-plan](steps/phase-4/07-phase-5-plan.md) | pending | |

## Latest handoff notes

### 03-alarms — done (6d6ad88)
- What exists: `web/src/{alarms,journal,route}.ts`, `ScreenView.mark`; `/api/journal` with `find`
  and `format=csv`; `View { element, draw?, alarms? }` in `main.ts`.
- Next step will use: `/api/history?tag=&from=&to=&points=`, `/api/values`, `route.ts`, `View`.
- Run: `cargo build -q && node scripts/browser-test.js /tmp`
- Decision: rows keep their place while the pointer or the focus is in the list; `--speed` does
  not shorten alarm delays.
- Open: the mark of a value is partly hidden by the value below it.

### 02-live-screens — done (80f77a7)
- What exists: `plantgate_svg::parts`, `/api/events?values=0&screen=ID` (events `draw`, `alive`);
  `web/src/zoom.ts`, `ScreenView.draw`, links from tiles and page ends; browser tests for a trip, a
  killed server, ways, zoom.
- Next step will use: `readAlarms`, `main.ts` (`here`, `drawView`), POST under `/api/alarms/`.
- Run: `cargo build -q && node scripts/browser-test.js /tmp`
- Decision: D-045; a wheel zooms, dragging pans, `0` shows everything.

### 01-shell — done (1aec422)
- What exists: `web/src/` (`main.ts`, `tree.ts`, `screen.ts` in a shadow tree, `link.ts`, `text.ts`
  en/tr, `settings.ts`), `scripts/web.sh`, `scripts/browser-test.js` (own CI job);
  `plantgate-web::page`, `plantgate_svg::{plain_svg, page_style}`; `/api` lists the addresses.
- Next step will use: `Link`, `screenView`, `stream` in `plantgate-web`, `svg::draw`.
- Run: `cargo build -q && node scripts/browser-test.js /tmp`
- Decision: a screen is drawn once per visit and does not move yet; TypeScript 7.1.2 pinned.

## Tried and rejected
(none yet)
