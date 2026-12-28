# plantgate — Project

> Planned in a claude.ai chat on 28 December 2026. This file changes when the plan changes.

## 1. Summary
A plant is written once, as a short text model: its equipment, how the pieces connect, what is
measured and what must raise an alarm. plantgate derives the rest: process screens, the tag
list, the alarm list, a simulator and checks. The same binary then collects live values,
evaluates alarms, keeps history and serves a web UI. The author never draws a screen and never
types a coordinate.

First users: owners and integrators of small power plants (hydro, solar) and similar
installations, where every screen is drawn by hand today and every change is risky.

## 2. Thesis and competitors
- Classic SCADA (WinCC, AVEVA, Ignition) and open-source tools (FUXA, Rapid SCADA, Scada-LTS)
  all have the author *draw* screens and bind tags by hand.
- Vendors are adding AI and text-based engineering, but inside their own platforms (Siemens
  SIMATIC AX WinCC Unified Elements and Engineering Copilot TIA; Ignition MCP and agent modules).
- Gap 1: a vendor-neutral, text-first model from which screens are derived, not drawn.
- Gap 2: verification. Requirements as tests, rule packs after ISA-101 (screens) and ISA-18.2
  (alarms), and a plan/apply step that shows what a change does to a live plant before it lands.
- Gap 3: one context. Operator, maintenance and an AI agent read the same model.
Not the aim: a PLC, a safety system, a certified product, or a drawing tool.

## 3. The model
Concepts (the language is fixed in phase 0/02; this is a sketch, not the grammar):

```
plant "Hydro unit 1"

unit HPU "Hydraulic power unit"
  tank T1 volume 800 l
  pump P1, P2 from T1 to header mode duty-standby
  accumulator A1..A4 on header
  valve Y9 "Main valve" from header to servo
  cooler C1 on T1
  measure pressure PT1 on header range 0..200 bar
  measure level LT1 on T1 range 0..100 %
  measure temperature TT1 on T1 range 0..90 C
  alarm PT1 < 120 bar priority high "Header pressure low"
  alarm LT1 < 20 % priority high "Oil level low"

source modbus tcp "10.0.0.5:502" unit 1
  PT1 input 100 u16 scale 0.1
```

- **Plant → unit → equipment.** Equipment kinds: tank, pump, valve, motor, accumulator,
  cylinder, filter, cooler, heat exchanger, generator, breaker, inverter, meter, generic.
- **Connections** between equipment (`from … to …`, `on …`) carry a medium (oil, water, air,
  power). They drive the layout and the flow animation.
- **Measures** (analog) and **states** (discrete) belong to equipment or a connection; each has
  a unit and a range.
- **Alarms**: a condition on a measure or state, a priority, a text, optional delay and deadband.
- **Templates and repetition**: a unit written once is used N times (`use inverter x 35`),
  with overrides.
- **Sources**: where a value comes from (Modbus first), kept apart from the plant description so
  the same plant can run on the simulator or on real devices.
- Ids are paths: `HPU/P1`, `HPU/PT1`. They are the tag names everywhere.

## 4. Architecture
```
            plant model (.plant, text)
                      │  parse → resolve → check
        ┌─────────────┼──────────────┬───────────────┐
   tag and alarm   layout engine   simulator      requirements,
       lists       → scene → SVG   (Modbus TCP)   rule packs, plan/apply
                      │
   plantgate (one binary, two modes)
     collect: read devices → tag store → alarm engine → buffer
     serve:   live stream (SSE) · history · web UI (embedded) · API · MCP
```
- One static binary; `collect` and `serve` run together on a central server at first and can be
  split later (collector at the plant).
- The layout engine produces a neutral scene (symbols, pipes, positions, bindings). The web
  backend writes SVG. Other backends are thin and optional.
- Live values go from the tag store to browsers over SSE; they are not database rows.
- History and alarm journal: embedded storage, chosen in phase 3.
- Every screen can be printed as text (`plantgate render --text`) so it is testable without a
  browser.

## 5. Phases
Each phase ends with a "next phase plan" step that writes the next phase's step files.

- **Phase 0 — Foundation:** model core types and stable ids; language v0 with located
  diagnostics; resolver (templates, ranges, repetition) and `plantgate check`, `stats`, `tags`,
  `alarms`; three example plants (hydraulic power unit, small solar plant, pump station).
- **Phase 1 — Simulator:** a behaviour model per equipment kind (pump raises pressure, tank
  level follows flows, valve states), scenarios (`trip P1 at 30 s`), a Modbus TCP server that
  serves the simulated values, `plantgate sim`; own Modbus framing, no dependency.
- **Phase 2 — Layout and process screen:** symbol library (plain, grey-scale, after ISA-101
  practice), automatic placement and pipe routing from the connections, scene model, SVG
  output, `render --text`, golden screens for every example, layout quality checks (overlaps,
  crossings, text fit).
- **Phase 3 — Runtime:** Modbus TCP/RTU collector, tag store with quality and timestamps, alarm
  engine (states after ISA-18.2: active, acknowledged, shelved, returned), history storage,
  SSE stream, `plantgate serve` against the simulator, load test.
- **Phase 4 — Web UI:** application shell, live process screens, equipment faceplates, alarm
  list and journal, trends, navigation from the unit tree, English and Turkish, light and dark,
  sign-in and roles; browser smoke test in a nightly CI job.
- **Phase 5 — Requirements, rules, safe change:** `brief.req` (requirements as tests), rule
  packs for screens and alarms, `plantgate plan` / `apply` (what a model change does to tags,
  alarms and screens of a running system), signed revisions and an audit trail.
- **Phase 6 — Agent tooling:** MCP server, a tested language card for system prompts, eval
  tasks with recorded runs, token benchmark against hand-made SCADA projects, a browser
  playground with the simulator (WASM).
- **Phase 7 — Commands:** command path in a separate process with its own permission, select
  and confirm, interlock conditions from the model, full audit; simulator only until the user
  decides otherwise (D-010).
- **Phase 8 — Release 0.1:** installer and Docker image, documentation site, demo plant,
  backup and restore, upgrade path, README numbers from scripts.

Later, each its own phase and optional: collector at the plant with store-and-forward; local
panel export (glidepane `.gp`); management app (alarm reports, maintenance, shifts) on specdesk;
3D plant view (tinythree); packaging and staged rollouts (edgeslot, edgeslot-fleet); OPC UA,
IEC 60870-5-104 and S7 sources; incident replay; anomaly detection.

## 6. Acceptance
- Phase 0: the hydraulic unit example is under 60 source lines and yields its tag and alarm
  lists; every diagnostic is located; `check` on a 10-unit, 350-inverter plant takes under 1 s.
- Phase 2: every example's screen has no overlapping symbols and no text outside its box, by an
  automatic check.
- Phase 3: 5,000 tags at 1 s on one process with measured CPU and memory; results in `results/`.
- Phase 6: agents build the three example plants from a written brief; pass rate, tokens and
  tool calls are recorded.

## 7. Risks
- **Layout quality** is the hardest part: a derived screen must look as if an engineer drew it.
  Mitigation: start with the hydraulic unit, keep manual hints in the model (order, side,
  group) but never coordinates.
- **Safety and liability:** see D-010. Monitoring first; commands late and opt-in.
- **Vendors move the same way.** The window for a neutral tool is limited; ship the model, the
  screen and the simulator early.
- **Scope:** one protocol (Modbus) and three example plants until 0.1.
- **Standards texts** (ISA-101, ISA-18.2, IEC 62443) are not copied into the repo; rule packs
  are our own rules of thumb that name what they are inspired by (D-014).

## 8. Out of scope until decided
PLC programming, IEC 61131-3 code generation, safety functions, redundancy, certified
cybersecurity, mobile apps, cloud hosting.
