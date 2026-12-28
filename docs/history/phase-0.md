# phase-0 — history

## Handoff notes

### skeleton — done
- What exists: workspace with `crates/plantgate-core` (empty `lib.rs`, `VERSION`) and
  `crates/plantgate-cli` (binary `plantgate`, `--version`, `--help`); scripts/setup.sh,
  check.sh, progress.py; CI workflow `ci`.
- Next step will use: `plantgate_core` as the home of the model types.
- Run: `bash scripts/check.sh`

### 01-model-core — done (f586db8)
- What exists: `plantgate_core::model`: `Plant` (flat lists in declaration order), `Id`
  (`parse`, `join`, `parent`), `Unit`/`Quantity`, `Tag::{Measure, State}`, `Alarm`, `Source`,
  `Builder`; each keyword enum has `word()`/`from_word()`.
- Next step will use: `Plant` fields directly, `Alarm::default_name`; the builder plant in
  `crates/plantgate-core/tests/common/mod.rs` (`hydraulic_unit()`).
- Run: `cargo test -p plantgate-core`
- Decision: D-017 alarm ids, D-018 no unit conversion, D-019 nodes are declared.
