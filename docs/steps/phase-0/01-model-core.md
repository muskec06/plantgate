# Phase 0 / 01 — Model core

**Goal:** The semantic plant model as plain Rust types (docs/PROJECT.md §3), with no parser yet.

**To do**
- `plantgate-core::model`: `Plant`, `Unit` (name, label, nested units), `Equipment` with a
  `Kind` (tank, pump, valve, motor, accumulator, cylinder, filter, cooler, heat exchanger,
  generator, breaker, inverter, meter, generic) and free key/value properties (`volume 800 l`).
- `Connection`: from one equipment (or a named node such as `header`) to another, with a
  `Medium` (oil, water, air, power, signal). `on <node>` attaches without direction.
- `Measure` (analog: quantity, unit, range) and `State` (discrete: named values) owned by an
  equipment, a node or a unit.
- `Alarm`: condition on a measure or state (`<`, `<=`, `>`, `>=`, `==`, `!=`), priority
  (low, medium, high, urgent), text, optional delay and deadband.
- `Source`: protocol-neutral address of a value (kind, device, address, type, scale), kept in
  its own list so a plant can run without any source.
- Stable ids from the model path (D-011): `HPU/P1`, `HPU/PT1`, nested `GEN/HPU/P1`. One
  function parses and prints them; ids are valid tag names.
- Quantities and units as a small closed set for now (pressure bar, level %, temperature C,
  flow l/min, speed rpm, power kW, voltage V, current A, frequency Hz); decide here how a unit
  is stored.
- A builder API so tests can assemble a plant in a few lines.
- Queries later steps need: equipment of a unit, by kind, connections of an equipment,
  measures and alarms of an id, all tags in a stable order.
- Unit tests for ids, queries and the builder.

**Done when:** `bash scripts/check.sh` is clean; a test builds the hydraulic unit of
PROJECT.md §3 (tank, two pumps, four accumulators, one valve, three measures, two alarms)
through the builder and counts equipment, connections, tags and alarms; push.

**Out of scope:** Parsing, templates and repetition, layout, simulation, any external dependency.
