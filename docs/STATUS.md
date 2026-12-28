# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-4/07-phase-5-plan
**Report counter:** 2 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-4-interim.md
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
| [04-faceplates-trends](steps/phase-4/04-faceplates-trends.md) | done | 5fbfdd5 |
| [05-languages](steps/phase-4/05-languages.md) | done | 5c1b2cf |
| [06a-sign-in](steps/phase-4/06a-sign-in.md) | done | 8f63c06 |
| [06b-network](steps/phase-4/06b-network.md) | pending: needs the user's answer | |
| [07-phase-5-plan](steps/phase-4/07-phase-5-plan.md) | pending | |

## Latest handoff notes

### 06a-sign-in — done (8f63c06)
- What exists: crate `plantgate-users` (`Users::{sign_in,who,sign_out,required}`, `add`, `remove`),
  `plantgate user`, `/api/session[/end]`, `session.rs` (`Who`), `session.ts`, journal of the door.
- Next step will use: `is_local` and `fields` in `plantgate-web/src/lib.rs`, `session::cookie_name`.
- Run: `cargo test -q -p plantgate-users -p plantgate-web`
- Decision: D-047, D-048; without `users.txt` the server is open to this computer, as before.
- Open: 06b waits for the user's answer; until then go on with 07. The licence texts of the
  external crates must come with a binary that is given to others (phase of the first release).

### 05-languages — done (5c1b2cf)
- What exists: `Plant::{texts,translate,labels,in_language}`, `Live::in_language`, `Told` per
  language in `plantgate-web`, `lang=CODE` on every address, `--lang` for tags, alarms, render.
- `scripts/texts.py` (in check.sh): no unused key, no text for people outside `text.ts`.
- Next step will use: `post()` in `plantgate-web/src/lib.rs` (`by`), `settings.userName`.
- Run: `cargo run -q -p plantgate-cli -- render examples/hydraulic-unit --lang tr --quality`
- Decision: D-046; a language without texts falls back to the texts as written.
- Open: only hydraulic-unit has Turkish texts; 4/06 needs the user's answer about the network.

### 04-faceplates-trends — done (5fbfdd5)
- What exists: `web/src/{chart,faceplate,trend}.ts` (`Chart.draw/point/timeAt`, `faceplate`,
  `trendView`), `?open=ID` in a screen's address; `/api/values?of=ID`, tags with `source`.
- Next step will use: `web/src/text.ts` (both tables), labels in the model and in `/api/plant`.
- Run: `cargo build -q && node scripts/browser-test.js /tmp`
- Decision: every unit has a chart of its own, no second scale; a tag keeps its colour.
- Open: ctrl + wheel zooms a trend; months of a big plant are read in full for every redraw.

## Tried and rejected
(none yet)
