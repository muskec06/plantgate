# Phase 4 — Web UI — history

## Steps

| Step | Status | Commit |
| --- | --- | --- |
| [01-shell](../steps/phase-4/01-shell.md) | done | 1aec422 |
| [02-live-screens](../steps/phase-4/02-live-screens.md) | done | 80f77a7 |
| [03-alarms](../steps/phase-4/03-alarms.md) | done | 6d6ad88 |
| [04-faceplates-trends](../steps/phase-4/04-faceplates-trends.md) | done | 5fbfdd5 |
| [05-languages](../steps/phase-4/05-languages.md) | done | 5c1b2cf |
| [06a-sign-in](../steps/phase-4/06a-sign-in.md) | done | 8f63c06 |
| 06b-network | moved to phase-5/00, needs the user's answer | |
| [07-phase-5-plan](../steps/phase-4/07-phase-5-plan.md) | done | 1a544b6 |

## Handoff notes

### 01-shell — done (1aec422)
- What exists: `web/src/` (`main.ts`, `tree.ts`, `screen.ts` in a shadow tree, `link.ts`, `text.ts`
  en/tr, `settings.ts`), `scripts/web.sh`, `scripts/browser-test.js` (own CI job);
  `plantgate-web::page`, `plantgate_svg::{plain_svg, page_style}`; `/api` lists the addresses.
- Next step will use: `Link`, `screenView`, `stream` in `plantgate-web`, `svg::draw`.
- Run: `cargo build -q && node scripts/browser-test.js /tmp`
- Decision: a screen is drawn once per visit and does not move yet; TypeScript 7.1.2 pinned.

### 02-live-screens — done (80f77a7)
- What exists: `plantgate_svg::parts`, `/api/events?values=0&screen=ID` (events `draw`, `alive`);
  `web/src/zoom.ts`, `ScreenView.draw`, links from tiles and page ends; browser tests for a trip, a
  killed server, ways, zoom.
- Next step will use: `readAlarms`, `main.ts` (`here`, `drawView`), POST under `/api/alarms/`.
- Run: `cargo build -q && node scripts/browser-test.js /tmp`
- Decision: D-045; a wheel zooms, dragging pans, `0` shows everything.

### 03-alarms — done (6d6ad88)
- What exists: `web/src/{alarms,journal,route}.ts`, `ScreenView.mark`; `/api/journal` with `find`
  and `format=csv`; `View { element, draw?, alarms? }` in `main.ts`.
- Next step will use: `/api/history?tag=&from=&to=&points=`, `/api/values`, `route.ts`, `View`.
- Run: `cargo build -q && node scripts/browser-test.js /tmp`
- Decision: rows keep their place while the pointer or the focus is in the list; `--speed` does
  not shorten alarm delays.
- Open: the mark of a value is partly hidden by the value below it.

### 04-faceplates-trends — done (5fbfdd5)
- What exists: `web/src/{chart,faceplate,trend}.ts` (`Chart.draw/point/timeAt`, `faceplate`,
  `trendView`), `?open=ID` in a screen's address; `/api/values?of=ID`, tags with `source`.
- Next step will use: `web/src/text.ts` (both tables), labels in the model and in `/api/plant`.
- Run: `cargo build -q && node scripts/browser-test.js /tmp`
- Decision: every unit has a chart of its own, no second scale; a tag keeps its colour.
- Open: ctrl + wheel zooms a trend; months of a big plant are read in full for every redraw.

### 05-languages — done (5c1b2cf)
- What exists: `Plant::{texts,translate,labels,in_language}`, `Live::in_language`, `Told` per
  language in `plantgate-web`, `lang=CODE` on every address, `--lang` for tags, alarms, render.
- `scripts/texts.py` (in check.sh): no unused key, no text for people outside `text.ts`.
- Next step will use: `post()` in `plantgate-web/src/lib.rs` (`by`), `settings.userName`.
- Run: `cargo run -q -p plantgate-cli -- render examples/hydraulic-unit --lang tr --quality`
- Decision: D-046; a language without texts falls back to the texts as written.
- Open: only hydraulic-unit has Turkish texts; 4/06 needs the user's answer about the network.

### 06a-sign-in — done (8f63c06)
- What exists: crate `plantgate-users` (`Users::{sign_in,who,sign_out,required}`, `add`, `remove`),
  `plantgate user`, `/api/session[/end]`, `session.rs` (`Who`), `session.ts`, journal of the door.
- Next step will use: `is_local` and `fields` in `plantgate-web/src/lib.rs`, `session::cookie_name`.
- Run: `cargo test -q -p plantgate-users -p plantgate-web`
- Decision: D-047, D-048; without `users.txt` the server is open to this computer, as before.
- Open: 06b waits for the user's answer; until then go on with 07. The licence texts of the
  external crates must come with a binary that is given to others (phase of the first release).

### 07-phase-5-plan — done (1a544b6)
- What exists: docs/steps/phase-5/00–06, docs/reports/2026-12-28-phase-4-phase-end.md.
- Next step will use: `lang::{compile,Origins,Diagnostic}`, `lang/codes.rs`, `layout::quality`.
- Run: `bash scripts/check.sh`
- Decision: 06b moved to phase-5/00 and waits for the user; the hash for unknown names is made
  only when somebody signs in (it had doubled the memory at the start).
- Open: the answer to phase-5/00; start with 01 without it.
