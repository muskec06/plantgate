# Phase 9 / 04 — MQTT in the model

**Goal:** `source mqtt "host:1883"` with rows such as
`PUMPS/PT1 topic "station/pump1/pressure" field "value.bar" scale 0.1 stale 60 s`.

**To do**
- `Address` has two kinds, a register and a topic; every place that prints, compares or lists it follows.
- `field` is a path in a JSON payload; without it the payload is the number. A state takes its raw number or one
  of its names. `stale` is needed: nobody asks an MQTT device, so its silence must have a length.
- `retained` allows a stored message to count as a value; without it only what arrives live does (D-101).
- Checks: a topic with a wildcard, a row without `stale`, one topic and field for two tags, `command mqtt`
  (refused: commands stay as in D-070 to D-072). No password in a plant: the review names where it belongs.
- Card, LANGUAGE.md, and an example that has both protocols.

**Done when:** check.sh is clean; golden files; every new diagnostic has a test and a hint; the size of the
card before and after is in the handoff note; push.

**Out of scope:** receiving values (05).
