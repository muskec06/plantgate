# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-1/01-fluid-network
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-0-phase-end.md
**Completed phases:** 0

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | done |
| 1 | Simulator | active |
| 2 | Layout and process screen | planned |
| 3 | Runtime (collector, tags, alarms, history, stream) | planned |
| 4 | Web UI | planned |
| 5 | Requirements, rules, safe change | planned |
| 6 | Agent tooling | planned |
| 7 | Commands | planned |
| 8 | Release 0.1 | planned |

## Phase 1 — Simulator

| Step | Status | Commit |
| --- | --- | --- |
| [01-fluid-network](steps/phase-1/01-fluid-network.md) | pending | |
| [02-behaviour](steps/phase-1/02-behaviour.md) | pending | |
| [03-scenarios](steps/phase-1/03-scenarios.md) | pending | |
| [04-modbus](steps/phase-1/04-modbus.md) | pending | |
| [05-serve-simulation](steps/phase-1/05-serve-simulation.md) | pending | |
| [06-phase-2-plan](steps/phase-1/06-phase-2-plan.md) | pending | |

## Latest handoff notes

### 05-phase-1-plan — done (ddccd78)
- What exists: docs/steps/phase-1/01–06; decisions on time, behaviour and scenarios.
- Next step will use: `Plant.connections`, `Equipment.properties`, the three examples.
- Run: `bash scripts/check.sh`
- Decision: D-024 fixed steps, D-025 behaviour by properties, D-026 `.scenario` files.

### 04-example-plants — done (087c567)
- What exists: `examples/{hydraulic-unit,solar-small,pump-station}/plant.plant`, all clean;
  `scripts/readme-numbers.py` (`--check` runs in check.sh); CI checks every example.
- Next step will use: the examples as the plants phase 1 has to simulate.
- Run: `cargo run -q -p plantgate-cli -- stats examples/hydraulic-unit`
- Open: one label holds for the whole name list, so names with different labels need a line each;
  a pump group's duty/standby is only a free property (`mode duty-standby`) without a meaning yet.

### 03-resolve-and-check — done (8e9ff69)
- What exists: `template`, `use … x N`, `set`; `Outcome.origins` (source place of every element);
  `lang/check.rs` (P1006, P1009–P1012), `lang/codes.rs` (`explain`); `plantgate_core::lists`
  (`tags`, `alarms` → `Table::to_text/to_csv`); CLI check, stats, tags, alarms, explain.
- Next step will use: `plantgate check|stats <path>`; `stats` prints `name: value` lines that a
  script can read (`source lines`, `units`, `equipment`, `tags`, `alarms`).
- Run: `cargo run -q -p plantgate-cli -- check tests/golden/resolve/ok/templates.plant`
- Decision: D-022 `set`, D-023 one diagnostic per place. The 10 × 35 plant (3150 tags) is
  tested to stay under 1 s in a debug build (tests/scale.rs).

## Tried and rejected
(none yet)
