# Phase 2 / 01 — Screens and scene

**Goal:** `plantgate-layout` decides what is on which screen and says it as data.

**To do**
- New crate `plantgate-layout` (depends on `plantgate-core` only).
- Screens (D-030): one per unit, and an overview of the top-level units with the connections
  between them. A small unit (up to about 25 symbols with its nested units) is drawn whole, with
  a frame around each nested unit; in a larger one a nested unit is a tile that opens its own
  screen. Equal instances of a template (`INV01..INV35`) become one table of tiles.
- Off-page ends: a connection to another screen ends in an arrow with that element's id.
- `Scene` (D-031): size, symbols (kind, id, box, side of flow), bars (nodes), pipes (points,
  medium, ids of both ends, direction), frames, tiles, value boxes (tag id, owner), texts; all
  numbers are whole grid units. No colours and no fonts in it.
- What a screen holds is computed here; places are all zero until step 02.
- `Resolved`/`Plant` must say which units come from the same template; add that to the model.
- `plantgate render <path> --text [--screen ID]`: the scene as sorted text lines.
- Golden text for the three examples.

**Done when:** check.sh is clean; every equipment, node and tag of each example is on at least
one screen (a test counts them); the solar field is one screen with a table of 35 tiles; push.

**Out of scope:** Positions, routing, SVG, hints in the language.
