# Phase 11 / 03 — Loads behind a transformer

**Goal:** The simulator feeds a factory: what motors, pumps and drives take is seen at the incoming feeder.

**To do**
- Today power flows from sources along the connections; a load at the end of a feeder takes nothing. An incoming
  supply (`generic`, `meter` or `breaker` without `from`) gives what the loads behind it need.
- A transformer changes the voltage, has small losses and warms up with its load; a drive has the speed and the power
  of its motor.
- An open breaker, disconnector or an earthed part leaves everything behind it without voltage and power.
- Inverters and generators in the same network: the supply takes the rest, which may be negative (export).
- `examples/solar-small` and all golden runs stay identical, or every difference is explained.

**Out of scope:** Short circuits, protection times, load flow with impedances: it shows how a plant behaves, and is no design calculation.

**Done when:** sums at every level of a small network are right by hand calculation, also after switching; push.
