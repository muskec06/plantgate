# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-15/04-phase-end
**Report counter:** 3 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2027-01-02-phase-14-phase-end.md
**Completed phases:** 0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | done |
| 1 | Simulator | done |
| 2 | Layout and process screen | done |
| 3 | Runtime | done |
| 4 | Web UI | done |
| 5 | Requirements, rules, safe change | done |
| 6 | Agent tooling | done |
| 7 | Commands | done, simulator only |
| 8 | Release 0.1 | ready; publishing waits for the user |
| 9 | More devices (word order, MQTT) and photos | done |
| 10 | Manners of real devices, TLS for MQTT | done |
| 11 | Electrical and factory devices | done |
| 12 | Energy: how much, where and when | done |
| 13 | Reports of a day and a month | done |
| 14 | Maintenance by use and time | done |
| 15 | Replay: the plant as it was | in progress |

## Steps of phase 15

| Step | Status | Commit |
| --- | --- | --- |
| [01-moment](steps/phase-15/01-moment.md) — every value and alarm at a moment that is over; command | done | ecd567b |
| [02-server](steps/phase-15/02-server.md) — asked from a server, and an hour that goes by | done | f43d567 |
| [03-page](steps/phase-15/03-page.md) — played on the screens, from an alarm straight to its moment | done | this push |
| [04-phase-end](steps/phase-15/04-phase-end.md) — an incident replayed, report, what comes next | pending | |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; `docs/guide/8-first-device.md` says how; values that are known to compare with |
| a later phase | OPC UA, IEC 60870-5-104, IEC 61850 or commands over MQTT: size and needs of each in the last report; or something else from "Later" in docs/PROJECT.md §5. Commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-15/03-page — done (this push)
- What exists: `#/past/HPU?at=MS&open=ID` (`web/src/past.ts`: `pastView`, `Then`, `trendDue`); `screenView`, `faceplate`, `cards` and `tree` take what was instead of what is; `whenSeen` in the journal and the alarm list, a click or Enter in a trend; body class `replay` for the frame; `/api/replay?of=ID,ID` for the values of some tags; guide page 4.
- Next step will use: `crates/stationowl-runtime/examples/incident.rs` (a recorded half hour for tests) or `serve --scenario --data` with a scenario of its own; `scripts/load-test.py --replay`.
- Run: `ONLY=past: node scripts/browser-test.js <folder for pictures>`
- Decision: the bar above the frame keeps the alarms of now and says so; times are on the clock of the reader's computer, as on every page.
- Open: the line of time does not show where nobody was looking, only the words beside the time do; an alarm that stood then goes on to the right edge.

### phase-15/02-server — done (f43d567)
- What exists: `crates/stationowl-web/src/past.rs`: `GET /api/past?at=&of=&format=text`, `GET /api/replay?from=&speed=&screen=&values=0` (events `moment` five times a second, `alarms`, `values`, `draw`, `end`, `plant`), `/screens/X.svg?at=`; `stationowl_web::drawing`; `past::{find, wanted, text, values, alarms}`; `stationowl render --data --at`; tool `running_past`; `load-test.py --replay`.
- Next step will use: `/api/replay` with the `Link` of the page as pattern (an EventSource begins again by itself: close it at `end`); `/api/journal?from=&to=` for the alarms on the line of time; `begin` in `/api/past`.
- Run: `cargo test -p stationowl-cli --test past`
- Decision: D-133. 5,000 tags with four people who look at a day of a gigabyte 600 times as fast: no scan late, first picture after 1.6 s (3.0 s at most), 1.4 processors.
- Open: an alarm that came and went between two pictures of a fast replay is only in the journal.

### phase-15/01-moment — done (ecd567b)
- What exists: `stationowl_runtime::past`: `Past::{open(folder, plant, time), until, next, moment}`, `Moment{time, seen, last, readings, alarms, missing, others}`, `Moment::stands`; `energy::moment` (a time as written); `stationowl past <path> --data <folder> --at <t> [ids] [--alarms] [--csv]`.
- Next step will use: `Past::until` and `next` for a stream; `live()` in `crates/stationowl-web/src/lib.rs` makes a screen of readings and alarms.
- Run: `cargo test -p stationowl-runtime --test past && cargo test -p stationowl-cli --test past`
- Decision: D-132.
- Open: the last minute of a day of a gigabyte takes 1.0 s. A `Past` sees what was written when it came to the end of the files, so near the present it has to be opened again. The last minutes of a run in which nothing changed count as not seen.

## Tried and rejected
(none yet)
