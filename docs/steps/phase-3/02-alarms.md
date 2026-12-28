# Phase 3 / 02 — Alarm engine

**Goal:** Alarms with a state, not only a condition.

**To do**
- States after common practice (inspired by ISA-18.2, D-014): normal, active unacknowledged,
  active acknowledged, returned unacknowledged; shelved for a time as a separate property.
- Delay: the condition must hold that long without a break. Deadband: it returns only when the
  value is back by the deadband. A state alarm has no deadband.
- Bad and offline values neither raise nor clear an alarm; the alarm shows that its value is not
  known. A device that is offline is an event of its own.
- Every change is an event (time, alarm, from, to, value, by whom); order is deterministic.
- Time is given from outside, so that tests and the simulator need no clock.
- `plantgate sim --alarms`: the events of a run; golden output for the example scenarios.

**Done when:** check.sh is clean; each transition has a test, delay and deadband at their exact
limits; the scenarios of the examples raise the alarms one expects; push.

**Out of scope:** Sounds, mail, sign-in (who acknowledges is a name for now), UI.
