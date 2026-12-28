# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-4/02-live-screens
**Report counter:** 1 completed steps (interim report at 4; phase report at phase end)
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
| [02-live-screens](steps/phase-4/02-live-screens.md) | pending | |
| [03-alarms](steps/phase-4/03-alarms.md) | pending | |
| [04-faceplates-trends](steps/phase-4/04-faceplates-trends.md) | pending | |
| [05-languages](steps/phase-4/05-languages.md) | pending | |
| [06-sign-in](steps/phase-4/06-sign-in.md) | pending | |
| [07-phase-5-plan](steps/phase-4/07-phase-5-plan.md) | pending | |

## Latest handoff notes

### 01-shell — done (1aec422)
- What exists: `web/src/` (`main.ts`, `tree.ts`, `screen.ts` in a shadow tree, `link.ts`, `text.ts`
  en/tr, `settings.ts`), `scripts/web.sh`, `scripts/browser-test.js` (own CI job);
  `plantgate-web::page`, `plantgate_svg::{plain_svg, page_style}`; `/api` lists the addresses.
- Next step will use: `Link`, `screenView`, `stream` in `plantgate-web`, `svg::draw`.
- Run: `cargo build -q && node scripts/browser-test.js /tmp`
- Decision: a screen is drawn once per visit and does not move yet; TypeScript 7.1.2 pinned.

### 06-phase-4-plan — done (46876bc)
- What exists: docs/steps/phase-4/01–07, phase-end report.
- Next step will use: `plantgate_web::serve`, the addresses under `/api`.
- Run: `bash scripts/check.sh`
- Decision: D-044 (`tsc` alone, `web/dist` committed).
- Open: phase-4/06 asks the user whether the server may listen on a network.

### 05-load-test — done (a49eb67)
- What exists: `scripts/load-test.py` (about 70 s, Linux) → `results/load-test.json`, shown in the
  README by `scripts/readme-numbers.py`; packed history (`record::find`); screens laid out once.
- Next step will use: the addresses of `plantgate-web` (`GET /`), PROJECT.md §5 "Phase 4".
- Run: `python3 scripts/load-test.py`
- Decision: D-043.
- Open: a trend over a whole day of 5,000 tags, half of them changing every second, reads about
  1 GB and takes about 1.3 s (extrapolated once by hand from a tenth of a day); an index or
  hourly files would help, not needed yet.

## Tried and rejected
(none yet)
