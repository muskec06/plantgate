# Phase 0 / 02 — Language v0

**Goal:** A `.plant` text is parsed into the model of step 01, with located diagnostics.

**To do**
- Fix the grammar, starting from the sketch in PROJECT.md §3: line-based, indentation for what
  belongs to a unit, `#` comments, `"quoted labels"`, lists (`P1, P2`) and ranges (`A1..A4`).
  Keep it small: one statement per line, keywords an engineer would guess.
- `plantgate-core::lang`: lexer, parser and AST with source positions; lowering from AST to the
  model. Hand-written, no parser dependency (D-003).
- Diagnostics type and printer (D-006): `file:line:col severity CODE message` + optional
  `hint:`. Codes `P0xxx` for syntax. Recover after an error so one run reports several.
- A plant may be one file or a folder of `.plant` files (one unit per file is the usual split).
- `docs/LANGUAGE.md`: the whole language on one page, with every statement form; it is the
  source for the agent card later, so keep it short and exact.
- Golden tests under `tests/golden/lang/`: accepted texts with the printed model, rejected
  texts with their diagnostics.

**Done when:** check.sh is clean; the PROJECT.md §3 sketch (adjusted to the fixed grammar)
parses to the same model the builder test of step 01 makes; ten rejected inputs give located
diagnostics with hints where one is obvious; push.

**Out of scope:** Templates and `use`, semantic checks (unknown names, ranges), the CLI
commands beyond what a test needs.
