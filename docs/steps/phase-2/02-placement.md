# Phase 2 / 02 — Placement

**Goal:** Symbols stand where an engineer would look for them.

**To do**
- Layered placement along the flow, left to right (D-030): break cycles at tanks (a return line
  goes back, it does not decide the order), give layers by longest path, order each layer to
  lower crossings (a fixed number of median sweeps, ties by declaration order), then straighten.
- Nodes are vertical or horizontal bars, as long as what they join. What hangs `on` something
  stands next to it (accumulators in a row above their header). Tanks stand at the bottom of oil
  units; the outside is at the edges.
- Boxes reserve room for the label and the value boxes of the symbol.
- Frames of nested units and tiles are placed the same way, one level at a time.
- Quality numbers per screen, printed by `render --quality`: overlaps, crossings of the straight
  lines, total length, fill, aspect ratio.
- Tests: no overlaps in the examples; the same input gives the same places; a plant of 200
  symbols on one screen is placed in under 1 s; adding a pump leaves the others in order.

**Done when:** check.sh is clean; golden scenes of the examples have no overlap and an aspect
ratio between 1:1 and 2.5:1; push.

**Out of scope:** Pipe routes, SVG, hints.
