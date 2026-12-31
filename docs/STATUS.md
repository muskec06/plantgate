# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-9/01-word-order
**Report counter:** 1 completed steps (interim report at 4; phase report at phase end)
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
| 8 | Release 0.1 | ready; publishing waits for the user |
| 9 | More devices (word order, MQTT) and photos | planned |

## Steps of phase 9

| Step | Status | Commit |
| --- | --- | --- |
| [01-word-order](steps/phase-9/01-word-order.md) — the order of the words of a value | pending | |
| [02-raw-values](steps/phase-9/02-raw-values.md) — `read --raw`, 64 bits, the guide for a first device | pending | |
| [03-mqtt-line](steps/phase-9/03-mqtt-line.md) — packets, a small broker, noise | pending | |
| [04-mqtt-model](steps/phase-9/04-mqtt-model.md) — `source mqtt` in the language | pending | |
| [05-mqtt-live](steps/phase-9/05-mqtt-live.md) — collector, quality, simulator | pending | |
| [06-photo](steps/phase-9/06-photo.md) — a photo in the faceplate | pending | |
| [07-phase-end](steps/phase-9/07-phase-end.md) — report, what comes next | pending | |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only, after 9/02; values that are known to compare with |
| a later phase | which part of "Later" in docs/PROJECT.md §5, if any; commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-8/09-one-clock — done (2b4f7c5)
- What exists: `clippy.toml` (`disallowed-methods`), `expect(clippy::disallowed_methods, reason = …)` where the clock may be read.
- 16 places in the product: cli `main` (`with_plant`), `mcp`, `serve`; command `main` (`send`, `may`), `serve`, `wire`; modbus `client`, `server`; revisions `door`; runtime `collector`, `history`, `lib` (`now`); web `http`, `lib` (`stream`), `session`. 14 in tests.
- Next step will use: the time as an argument; a new adapter gets an `expect` with its reason.
- Run: `cargo clippy --workspace --all-targets -- -D warnings`
- Decision: D-098. Tried on purpose in core, layout, svg, sim, `alarms.rs` and `desk.rs`: refused in all six.

### phase-8/08-short-stories — done (bb39123)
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

## Tried and rejected
(none yet)
