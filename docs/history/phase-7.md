# phase-7 — history

## Handoff notes

### 00-questions — done (738f8a1)
- What exists: the owner's answers as D-070 to D-073, and the steps 01 and 02 changed after them.
- Next step will use: `crates/plantgate-core/src/lang` (`parser.rs`, `resolve.rs`, `check.rs`),
  `docs/LANGUAGE.md`, `docs/CARD.md`.
- Run: `plantgate explain P1011` (an address used twice, the pattern for commands)
- Decision: D-070, D-071, D-072, D-073.
- Open: `plantgate-runtime --test change` failed once in check.sh; 366 runs, also under load, did not
  show it again. When it fails, keep the message: the exact times in it are the suspects.
