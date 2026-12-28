# Phase 0 / 03 — Resolve and check

**Goal:** Templates, repetition and semantic checks; the first useful commands.

**To do**
- Templates: `template <name>` holds a unit body; `use <template> as <name>` and
  `use <template> x N` (names `INV01..INV35`, zero-padded to the width of N) with overrides
  for properties, ranges and alarm limits. Sources in a template take an address offset or
  step per instance.
- `plantgate-core::resolve`: AST → resolved model; every element keeps the position it came
  from so later diagnostics can point at source lines.
- Semantic checks with codes `P1xxx`: unknown name, duplicate id, connection to nothing,
  equipment that nothing connects to (warning), alarm on an unknown measure, limit outside
  the measure's range, unit mismatch between a limit and its measure, measure without a
  source when any source exists (warning), two values on one source address.
- CLI: `plantgate check <path>` (diagnostics + one summary line, exit code 1 on errors),
  `plantgate stats <path>` (counts per kind and unit, resolve time),
  `plantgate tags <path> [--csv]` and `plantgate alarms <path> [--csv]`.
- `plantgate explain <CODE>` prints what a diagnostic code means and how to fix it; a test
  fails when a code used in the sources has no explanation.
- Golden tests for resolve and for every check.

**Done when:** check.sh is clean; a plant of 10 units × 35 instances of one template resolves
to the expected tag count and `check` takes under 1 s on it; every `P1xxx` code has a test and
an explanation; push.

**Out of scope:** Layout hints, simulation behaviour, requirements (`brief.req`), sources
other than their addresses.
