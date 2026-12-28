# Phase 2 / 03 — Pipe routing

**Goal:** Pipes run at right angles, clear of symbols, and are easy to follow.

**To do**
- Ports per kind and side; several pipes on one side get their own port or join in a junction.
- Orthogonal routes through the gaps between layers: each gap has tracks, pipes of one node
  share a track, the order of the tracks keeps crossings low. Return lines run around the
  outside.
- Crossings are marked (a gap in the pipe that crosses), junctions get a dot.
- Quality numbers: crossings, bends, pipes through symbols (must be 0), parallel pipes closer
  than one track (must be 0). Limits per example are in a test, so a change that makes a screen
  worse fails.
- Test with random plants from a fixed seed: no pipe through a symbol, all ends connected.

**Done when:** check.sh is clean; the examples have no pipe through a symbol and no overlap of
pipes; push.

**Out of scope:** SVG, moving symbols to improve routes beyond one feedback pass.
