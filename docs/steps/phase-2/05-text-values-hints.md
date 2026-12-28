# Phase 2 / 05 — Text, values and hints

**Goal:** Nothing on a screen is cut or covered, and the author can correct the order of things
without coordinates.

**To do**
- Text width from an own table of character widths that is wider than the usual sans fonts
  (D-032), with Turkish letters; long labels wrap to two lines, then shorten with "…".
- Value boxes sized by range, unit and digits; states by their longest value; a place next to
  the owner that covers nothing.
- Hints in the language (D-005): `side left|right|top|bottom` and `order N` on equipment and
  nodes, `screen own|inline` on units; checked, documented, golden-tested.
- Automatic check of every screen: text inside its box, no box over another, contrast of the
  theme colours; `plantgate check --screens` reports violations with codes P3xxx.
- README: a picture of one example, made by a script.

**Done when:** check.sh is clean and includes the screen check for all examples; the acceptance
line of PROJECT.md §6 for phase 2 holds; push.

**Out of scope:** Web UI, printing, other fonts.
