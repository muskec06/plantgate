# Phase 0 / 04 — Example plants

**Goal:** Three example plants that later phases simulate, draw and run, and that prove the
language says real things briefly.

**To do**
- `examples/hydraulic-unit`: the oil hydraulic unit of a small hydro turbine: tank with level
  and temperature, two pumps in duty/standby, accumulator bank, filters, cooler with its pump,
  main valve, servo valves to a guide vane and a runner cylinder, brake; pressures, positions
  and pump hours; about 15 alarms with priorities. Target: under 60 source lines.
- `examples/solar-small`: a small solar plant from one inverter template used 35 times, string
  measures, a plant meter and a grid breaker; Modbus sources with an address step per inverter.
- `examples/pump-station`: a water pump station with two tanks, three pumps, valves and flow
  meters; the plain case for layout work.
- Generic names only (D-013); invented but plausible values and limits; a short README in each
  folder saying what the plant is.
- `scripts/readme-numbers.py`: the README example table (units, equipment, tags, alarms, source
  lines) from `plantgate stats`, with `--check` wired into check.sh.
- CI: `plantgate check` on every example.
- Note in the handoff what was awkward to say in the language; fix what is cheap, list the rest
  under "Open".

**Done when:** check.sh and CI are clean; all three examples pass `check` without warnings;
the README table is generated; push.

**Out of scope:** Screens, simulation, real device addresses of any existing plant.
