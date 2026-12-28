# Phase 1 / 01 — Fluid network

**Goal:** `plantgate-sim` turns a plant into a stepped simulation in which pressures, flows and
tank levels follow from the equipment and its connections.

**To do**
- New crate `plantgate-sim` (depends on `plantgate-core` only). `Simulation::new(&Plant)`,
  `step()`, `time()`, `value(&Id)`. Time is counted in whole steps of 0.1 s (D-024); no clock.
- Network: every node and every equipment with a fluid medium (oil, water, air, or none written)
  is a point with a pressure; connections join points. One implicit solve per step, fixed number
  of sweeps, fixed order, so results are identical on every machine we test on.
- Behaviour per kind: tank (fixed pressure, volume follows the net flow, never below 0 or above
  full), pump (adds pressure, no reverse flow), valve (open or closed), accumulator (stores
  volume against pressure), filter and cooler (small resistance), cylinder and everything else
  (a dead end or a plain passage).
- Parameters come from equipment properties (D-025) with plausible defaults: `volume`, `flow`,
  `pressure`. List the known ones in docs/LANGUAGE.md "Simulation".
- Measures of pressure, level and flow read the point or equipment they are `on`.
- Tests: volume is conserved in a closed loop; a pump fills an accumulator; a closed valve stops
  the flow; two runs give identical numbers; the hydraulic unit and the pump station reach a
  steady state inside their ranges.

**Done when:** check.sh is clean; those tests pass; 10 simulated minutes of each example take
under 1 s in a debug build; push.

**Out of scope:** Automatic start and stop, temperatures, the electrical side, states, scenarios,
serving, any new syntax.
