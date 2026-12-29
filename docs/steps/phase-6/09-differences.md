# Phase 6 / 09 — Units of a template that differ

**Goal:** A unit that is equal to others but for its device, or for one measure more, stays a `use` of the
template. The runs of step 08 showed that such units were written out or the template was copied.

**To do**
- `use … device "…"`: another device in place of the one the template names, for sources and commands.
- Below `use` may stand what may stand in a unit, not only `set`. It counts as if it stood at the end of
  the template, so `offset` and `step` move it too.
- LANGUAGE.md, CARD.md, golden tests; the good answers of `shorten-wells` and `change-solar-plant`.
- Both tasks are given to the models of step 08 again, with the same briefs; the length of the plants
  is compared.

**Done when:** check.sh is clean; both plants are the same ones as before by `plan`; the runs are
recorded; push.

**Out of scope:** Taking something away from a template; variables and conditions in templates.
