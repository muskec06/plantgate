# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-0/05-phase-1-plan
**Report counter:** 4 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-0-interim.md
**Completed phases:** none

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | active |
| 1 | Simulator | planned |
| 2 | Layout and process screen | planned |
| 3 | Runtime (collector, tags, alarms, history, stream) | planned |
| 4 | Web UI | planned |
| 5 | Requirements, rules, safe change | planned |
| 6 | Agent tooling | planned |
| 7 | Commands | planned |
| 8 | Release 0.1 | planned |

## Phase 0 — Foundation

| Step | Status | Commit |
| --- | --- | --- |
| [01-model-core](steps/phase-0/01-model-core.md) | done | f586db8 |
| [02-language-v0](steps/phase-0/02-language-v0.md) | done | 90cf913 |
| [03-resolve-and-check](steps/phase-0/03-resolve-and-check.md) | done | 8e9ff69 |
| [04-example-plants](steps/phase-0/04-example-plants.md) | done | 087c567 |
| [05-phase-1-plan](steps/phase-0/05-phase-1-plan.md) | pending | |

## Latest handoff notes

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

### 02-language-v0 — done (90cf913)
- What exists: `plantgate_core::lang`: `Files::load(path)`, `compile(&Files) -> Outcome { plant,
  diagnostics }`, `Diagnostic::render`; lexer → parser → `ast` → `resolve` (expand, declare,
  connect); `Plant` prints one element per line; docs/LANGUAGE.md.
- Next step will use: `resolve.rs` (`Item` carries the unit a statement is in; templates expand
  there), codes P0001–P0016 (syntax) and P1001–P1004, P1007 (names, types).
- Run: `cargo test -p plantgate-core --test golden`
- Decision: D-020 one mistake per line, D-021 golden files. `station N` instead of the sketch's
  `unit 1`, which reads like a plant unit.

## Tried and rejected
(none yet)
