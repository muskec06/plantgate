# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-8/09-one-clock
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-31-phase-8-interim.md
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
| 6 | Agent tooling | done |
| 7 | Commands | done, simulator only |
| 8 | Release 0.1 | ready; publishing waits for the user; one step more before a first real device |

## Steps of phase 8 that are open or new

Proposed by the user on 2026-12-31 after ideas of the language Blood. No new dependency (D-003).

| Step | Status | Commit |
| --- | --- | --- |
| [07-line-noise](steps/phase-8/07-line-noise.md) | done | 6bc0a75 |
| [08-short-stories](steps/phase-8/08-short-stories.md) | done | this push |
| [09-one-clock](steps/phase-8/09-one-clock.md) | pending | |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; values that are known to compare with |
| a later phase | which part of "Later" in docs/PROJECT.md §5, if any; commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-8/08-short-stories — done (this push)
- What exists: `crates/stationowl-runtime/tests/told/mod.rs` (`every`, `tell`), `src/alarms/stories.rs` (11 events), `crates/stationowl-command/src/desk/stories.rs` (13 events, three kinds of device).
- Next step will use: nothing of it; both machines take the time as an argument already, only their tests read the clock.
- Run: `STORY_LONGER=1 cargo test -p stationowl-runtime --lib every_short -- --nocapture`
- N: 6 for the alarm (1,771,561 stories, 0.7 s), 5 for the desk (3 × 371,293, 1.2 s); CI one longer. No rule was broken; 12 of 12 mistakes made on purpose were found, by the older tests too.
- Decision: a shelved alarm is still recorded, as before (D-014); the draft of the step had it otherwise.

### phase-8/07-line-noise — done (6bc0a75)
- What exists: `crates/stationowl-modbus/tests/noise/mod.rs` (`Noise`, `each`), `src/noisy.rs` (headers, requests, answers, a client against bad devices), `crates/stationowl-sim/tests/noise.rs`.
- Next step will use: `each(what, count, make, hold)` prints the seed and the bytes; nothing of it is needed for 08.
- Run: `NOISE_SEED=5 NOISE_TIMES=10 cargo test -p stationowl-modbus --lib noisy -- --nocapture`
- check.sh: 150,300 cases in 1.3 s and 120 connections with up to 12 frames in 2.4 s; once 6,012,000 and 2,250. No mistake was found in the code; 8 of 8 mistakes made on purpose were.
- Open: an adapter that opens a serial line would need the same.

### phase-8/new-name — done (3df05bf)
- What exists: everything is called `stationowl`; `BEFORE` in `format.rs` and `record.rs` and `read` in stationowl-revisions still know data folders written under `plantgate`.
- Next step will use: `stationowl-<area>` crates, binary `stationowl`, `STATIONOWL_PASSWORD`.
- Run: `cargo run -q -p stationowl-cli -- --help`
- Decision: D-096. History, reports, step files and older decisions keep the old name.
- Open: nothing; the repository keeps the name `plantgate` for now (D-097), so addresses with `muskec06` are right.

## Tried and rejected
(none yet)
