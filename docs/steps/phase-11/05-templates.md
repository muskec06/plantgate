# Phase 11 / 05 — Templates for usual devices

**Goal:** A meter, a feeder relay, a transformer monitor or a drive is one `use` line and an address.

**To do**
- A folder of templates in the repository with generic register maps of our own, each with a short manual as
  `tests/device/MANUAL.md` has one; numbers of real devices come from their manuals and are replaced with `set`.
- Decide how a plant takes a template from another file without copying (the folder of the plant already is one model).
- `review` of each template is clean; the simulator serves each of them.

**Out of scope:** Names, logos and register lists of makers (D-013).

**Done when:** each template is read from the simulator with every value `good`; the guide shows one; push.
