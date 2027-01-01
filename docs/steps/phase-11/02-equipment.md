# Phase 11 / 02 — Transformer, switchgear, drive

**Goal:** The devices of a switchroom and a factory are equipment with symbols of their own.

**To do**
- Kinds: `transformer`, `disconnector`, `earthing-switch`, `drive` (frequency converter); plain symbols of our own.
- The words of their states: open, closed, earthed, running, fault; a switch in between (`moving`) is neither.
- Properties that the simulator and `review` know: `rated` in kVA, `voltage`, `secondary`; the rest is information.
- No commands for disconnector, earthing switch and transformer: whoever switches them stands before them.
- Card, language page, golden screens, evals still pass. Say on the page that stationowl shows positions and that
  locks between switches belong into the switchgear.

**Out of scope:** Colours by voltage (04); how loads are fed (03).

**Done when:** a single-line screen with all of them has no overlap by the automatic check, looked at in light and dark; push.
