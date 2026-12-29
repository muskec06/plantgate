# Phase 7 / 01 — Commands in the model

**Goal:** The plant says what can be commanded, how it is written to the device and under which conditions.

**To do**
- A line of the language for commands of an equipment with its address (start, stop, open, close,
  reset; D-070), one for conditions (`condition`, D-073); the card,
  LANGUAGE.md and checks: an address used twice, one that is read-only, a command without a state that
  shows its effect.
- `plantgate commands`: the list with conditions.

**Done when:** check.sh is clean; golden files; an example has commands; push.

**Out of scope:** Sending anything; set points.
