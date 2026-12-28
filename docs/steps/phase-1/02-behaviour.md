# Phase 1 / 02 — Behaviour of the whole plant

**Goal:** Every tag of the three examples has a live, plausible value.

**To do**
- Automatic pumps from properties (D-025): `control PT1 start 130 bar stop 160 bar` and
  `mode duty-standby | duty | manual`; the standby pump starts when the duty pump has a fault or
  the value keeps falling. This stands for the plant's own PLC; it is not a control feature.
- Slow values: temperature (losses heat a tank, a running cooler cools it, inverters heat with
  load), hours, energy.
- Electrical side: inverters feed power by irradiance, power adds up along the connections, an
  open breaker stops it, a meter reads it; voltage, current and frequency follow from nominal
  values.
- States follow the equipment by value name (`stopped/off`, `running/on`, `fault`, `open`,
  `closed`, `tripped`, `clean`, `clogged`, …); one table in the code and in docs/LANGUAGE.md.
- A measure with no behaviour rests at a fixed point of its range; a list function names those.
- Add the control properties to the examples. Checks: a `control` word that is not a measure and
  a `start`/`stop` unit that differs from it are diagnostics (P1xxx, with golden tests).

**Done when:** check.sh is clean; in all three examples only the
surroundings (irradiance, air temperature, grid frequency, turbine speed) rest, no value
leaves its range in 10 simulated minutes and no alarm condition holds in the steady state; a
fault of P1 makes P2 take over; push.

**Out of scope:** Scenario files, noise, serving.
