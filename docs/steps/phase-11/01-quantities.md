# Phase 11 / 01 — Electrical quantities

**Goal:** What an energy meter or a feeder relay measures can be written, shown and simulated.

**To do**
- Quantities with their units: apparent power `kVA` `MVA`, reactive power `kvar` `Mvar`, power factor, harmonic
  distortion `%`, reactive energy `kvarh` `Mvarh`; current also in `kA`.
- A power factor has no unit: decide how it is written and shown.
- Simulator: `power-factor 0.9` on machines; reactive power adds up, and current follows the apparent power.
- Card, language page, golden tests. A plant without the new words gives identical output.

**Out of scope:** New kinds of equipment; loads that are fed by a grid (03).

**Done when:** the values of a busbar with two machines are right by hand calculation; mistakes made on purpose are found; push.
