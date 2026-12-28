# phase-1 — history

## Handoff notes

### 03-resolve-and-check — done (8e9ff69)
- What exists: `template`, `use … x N`, `set`; `Outcome.origins` (source place of every element);
  `lang/check.rs` (P1006, P1009–P1012), `lang/codes.rs` (`explain`); `plantgate_core::lists`
  (`tags`, `alarms` → `Table::to_text/to_csv`); CLI check, stats, tags, alarms, explain.
- Next step will use: `plantgate check|stats <path>`; `stats` prints `name: value` lines that a
  script can read (`source lines`, `units`, `equipment`, `tags`, `alarms`).
- Run: `cargo run -q -p plantgate-cli -- check tests/golden/resolve/ok/templates.plant`
- Decision: D-022 `set`, D-023 one diagnostic per place. The 10 × 35 plant (3150 tags) is
  tested to stay under 1 s in a debug build (tests/scale.rs).
