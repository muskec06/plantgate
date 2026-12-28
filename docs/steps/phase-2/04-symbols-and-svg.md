# Phase 2 / 04 — Symbols and SVG

**Goal:** A screen that can be looked at.

**To do**
- New crate `plantgate-svg`: `Scene` → SVG text, no dependency (D-003). Own symbols, drawn from
  scratch, one per equipment kind, in a table of shapes on the grid; plain and grey (inspired by
  ISA-101 practice, D-014), no third-party artwork.
- Colours only through CSS classes and variables, light and dark; medium by line style and a
  quiet tint; colour is kept for alarms.
- Every element carries `data-id` with its model id, so the web UI can bind live values without
  another file. Text is escaped.
- `plantgate render <path> [--screen ID] [-o DIR]` writes one SVG per screen;
  `--at N [--scenario FILE]` puts simulated values in it.
- A sheet with all symbols as a golden file. Golden SVGs of the examples; screenshots through
  the preinstalled browser are looked at in the session, not committed.

**Done when:** check.sh is clean; the SVGs are well-formed (tested), look right in light and
dark, and the numbers of a simulated moment are in them; push.

**Out of scope:** Animation, interaction, icons for alarms in the UI.
