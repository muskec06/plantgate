# Phase 4 / 02 — Live screens

**Goal:** The process screens move with the plant.

**To do**
- The page takes the SVG once and changes only what the stream says: value texts, running and
  stopped, tank levels, alarm frames, bad and offline values. The rules come from the server
  (`plantgate-svg` stays the only place that knows them): the stream carries ready texts and
  classes, or a screen model the page applies blindly.
- Connection lost: values are marked as old at once, the page reconnects by itself with pauses,
  and takes everything again.
- Page ends lead to the other screen, tiles of the overview to their unit. Zoom and pan with
  mouse, touch and keyboard; a screen fits the window at first.

**Done when:** check.sh is clean; browser test: after a trip in the simulator the pump on the
screen turns, without a reload; the server killed and started again; the live screen equals a
freshly drawn one; push.

**Out of scope:** Faceplates, trends.
