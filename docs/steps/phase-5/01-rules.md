# Phase 5 / 01 — Rules for a good model

**Goal:** `plantgate review <path>` says what is allowed but unwise, with the place and a reason.

**To do**
- Rule = code, severity, one-line message, located like a diagnostic (D-006); codes `R1xxx`,
  explained by `plantgate explain`. `check` stays for what is wrong, `review` for what is poor.
- Screens: more than about 40 values on one screen, equipment without a label, a measure without
  a range, a unit that no screen explains, a language with missing texts.
- Alarms: no alarm on a measured quantity that protects equipment, share of priorities far from
  the usual pyramid (few urgent), limits outside or at the edge of the range, no deadband on a
  noisy quantity, no delay on a level, two alarms with the same text, more than one alarm that
  comes from the same cause at once in the simulator's fault scenarios.
- A rule is switched off for one thing in the model, with a reason: `allow R1003 "why"`.
- Rules are written in our own words; standards are named, not quoted, and nothing claims
  conformance (D-010).

**Left for a later step:** alarms that come from one cause at once in the simulator's fault
scenarios (needs a run, so it belongs to `verify`, step 02).

**Done when:** check.sh is clean; a golden test for every rule; the examples are free of findings
or say why; push.

**Out of scope:** Rules written by users.
