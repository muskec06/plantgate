# Lasting decisions

Every session reads this. One line each: `D-NNN | date | step | decision | reason`.
A changed decision is not deleted; "→ changed by D-MMM" is appended.

| No | Date | Step | Decision | Reason |
| --- | --- | --- | --- | --- |
| D-001 | 2026-12-28 | planning | Rust stable, edition 2024, cargo workspace; one crate per area (`plantgate-core`, `plantgate-cli`, later `plantgate-sim`, `plantgate-layout`, `plantgate-svg`, `plantgate-modbus`, …) | One static binary for server and small boards; compiler errors give the agent quick feedback; WASM later for a playground |
| D-002 | 2026-12-28 | planning | The plant model text (`.plant`) is the single source of truth; screens, tag and alarm lists, simulator setups and reports are outputs | Nothing is defined twice; an agent edits one short file |
| D-003 | 2026-12-28 | planning | `plantgate-core` has zero external dependencies; protocols, storage and external tools sit behind adapter crates | The critical path stays ours; a broken dependency cannot stop the model |
| D-004 | 2026-12-28 | planning | Licence: proprietary, all rights reserved (LICENSE); copyright Mustafa Keceli; source header `Copyright (C) 2026 Mustafa Keceli. All rights reserved.` + `Proprietary: see LICENSE.`; the repo is public only for GitHub Actions and will be made private | Owner's decision: protect rights; no open-source grant while public |
| D-005 | 2026-12-28 | planning | Semantic, not geometric: the model has no pixel coordinates; the layout engine places symbols and pipes; hints (order, side, group) are allowed | Screens are derived, so a plant change cannot leave a stale drawing |
| D-006 | 2026-12-28 | planning | Diagnostics: `file:line:col severity CODE message` and an optional one-line `hint:`; commands print summaries by default | Cheap, exact feedback for agents |
| D-007 | 2026-12-28 | planning | Simulator first; tests run only in the session container or GitHub Actions; no step needs a real device or the user's computer | The owner tests through Claude and CI |
| D-008 | 2026-12-28 | planning | Everything in the repo is English; chat with the user is Turkish | Same as the owner's other repos |
| D-009 | 2026-12-28 | planning | One binary with two modes (`collect`, `serve`), together at first; web UI is TypeScript + SVG built to static files embedded in the binary, no Node at runtime; live values go over SSE | Simple install; the collector can move to the plant later without a rewrite |
| D-010 | 2026-12-28 | planning | Safety scope: monitoring first; commands only from phase 7, in a separate process with its own permission, on the simulator until the user decides; protection stays in the PLC or device; no safety or standards certification is claimed | Liability; a monitoring bug must not be able to write to a device |
| D-011 | 2026-12-28 | planning | Deterministic outputs; ids are stable model paths (`HPU/P1`, `HPU/PT1`) used as tag names everywhere | Golden tests; history survives rebuilds |
| D-012 | 2026-12-28 | planning | The core is independent of the owner's other repos (specdesk, glidepane, tinythree, edgeslot, edgeslot-fleet, sunowl); exports to them are optional adapter crates in later phases | The product must work if any of them is missing |
| D-013 | 2026-12-28 | planning | Examples use generic names; no real plant or operator names, logos or third-party screenshots in the repo | The reference screens the owner was shown belong to others |
| D-014 | 2026-12-28 | planning | ISA-101, ISA-18.2 and IEC 62443 inspire rule packs and design; their texts are not copied and compliance is not claimed | Copyright of the standards; honest claims |
| D-015 | 2026-12-28 | planning | Dependencies only under MIT, BSD, Apache-2.0, ISC, Zlib or MPL-2.0; pinned; each with a named fallback | A proprietary product cannot link copyleft code |
| D-016 | 2026-12-28 | planning | Product UI in English and Turkish, light and dark themes, SI units | First users are in Turkey; the product should travel |
| D-017 | 2026-12-28 | phase-0/01 | An alarm's id is its tag's id plus a name (`HPU/PT1/low`); the default name comes from the comparison, never from the limit | Alarm history survives a changed limit; a second alarm in the same direction needs a written name |
| D-018 | 2026-12-28 | phase-0/01 | A number keeps the unit it was written in; there is no conversion between units | Outputs show what the engineer typed; comparing two units is a diagnostic, not a guess |
| D-019 | 2026-12-28 | phase-0/01 | Junctions such as `header` are declared (`node header`), not created by use | A mistyped name must be an error, not a new junction |
| D-020 | 2026-12-28 | phase-0/02 | One line is one statement and reports at most one mistake; names are looked up only when the syntax is clean | One run shows every real mistake without a trail of follow-up errors |
| D-021 | 2026-12-28 | phase-0/02 | Golden files live in `tests/golden/` at the root as `<name>.plant` + `<name>.txt`; `UPDATE_GOLDEN=1` rewrites them | Shared by all crates; a changed output is a readable diff |
| D-022 | 2026-12-28 | phase-0/03 | `set` lines override what a template says, only for elements that exist in or below their own unit; an outer unit wins over an inner one | A mistyped override is an error; the result does not depend on line order across units |
| D-023 | 2026-12-28 | phase-0/03 | The same mistake in many instances of a template is one diagnostic with a count | 35 inverters must not print 35 lines |
| D-024 | 2026-12-28 | phase-0/05 | Simulated time is a count of fixed 0.1 s steps; tests call `step()`, serving runs the same steps by the clock; no randomness | Same plant and scenario, same numbers |
| D-025 | 2026-12-28 | phase-0/05 | Behaviour is built in per equipment kind and tuned by known properties (`flow 45 l/min`, `control PT1 start 130 bar stop 160 bar`); the model has no expressions or scripts | The plant text stays a description; an agent cannot hide logic in it |
| D-026 | 2026-12-28 | phase-0/05 | What happens in a test run is written in `.scenario` files, apart from the plant: timed events and `expect` lines only | The plant is true for every run; expectations make a run verifiable |
| D-027 | 2026-12-28 | phase-1/02 | A state follows its equipment through the names of its values (`stopped`, `running`, `fault`, …), one fixed table in `machine.rs` and docs/LANGUAGE.md | No mapping to write in the model; an unknown name rests instead of guessing |
| D-028 | 2026-12-28 | phase-1/04 | `plantgate-modbus` knows only the reading functions 1–4; there is no code that builds or accepts a writing frame | D-010 holds by construction until phase 7 |
| D-029 | 2026-12-28 | phase-1/04 | A value that does not fit its register saturates; the server refuses a block with one missing address | A wrapped number looks real; most devices refuse the same way |
| D-030 | 2026-12-28 | phase-1/06 | One screen per unit and an overview; layered placement along the flow, left to right, own code; equal template instances become a table | Process screens are read along the flow; general graph layouts are not, and a library would decide the look |
| D-031 | 2026-12-28 | phase-1/06 | The layout ends in a neutral `Scene` in whole grid units, without colours or fonts; `plantgate-svg` is one backend | Golden text tests, other backends later, no float differences |
| D-032 | 2026-12-28 | phase-1/06 | Text width comes from an own, slightly wide table of character widths, not from a font or browser | Layout runs without a browser and is the same everywhere; text that fits the table fits the usual fonts |
| D-033 | 2026-12-28 | phase-2/02 | Frames are drawn first and placed as boxes with fixed ports; a pipe that passes a column has its own place in it and its own upright track in every gap | No pipe can run through a symbol by construction, instead of a path search that may fail |
| D-034 | 2026-12-28 | phase-2/03 | `quality()` reads faults from the finished scene, independent of the layout code; 300 random plants run in every test | Layout errors are rare combinations that examples do not show |
