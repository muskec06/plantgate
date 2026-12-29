# Phase 7 / 04c — Motion that says something

**Goal:** What moves on the screen moves in the plant.

**To do**
- A pipe shows a flow only where the model and the values prove one (a running pump, an open valve, a meter above zero);
  where nothing is known it stays still. The rule is decided by the server (D-045) and tested.
- A running pump, motor or fan is seen to run; a level and a needle glide to their new value.
- An alarm that nobody acknowledged blinks slowly, an acknowledged one stands still.
- Off with one switch, and with `prefers-reduced-motion`; still when the connection is lost or the page is hidden.
- Measure the cost in the browser on the largest example and write it down.

**Done when:** check.sh is clean; browser tests with and without motion; the cost is known; push.

**Out of scope:** Cards and overview (04d).
