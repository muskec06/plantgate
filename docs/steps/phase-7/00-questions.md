# Phase 7 / 00 — Questions before the first command

**Goal:** The user decides the scope; nothing of phase 7 is coded before.

**To do**
- Which commands: only on and off (start, stop, open, close, reset; recommended first), or set points too?
- Who: a permission of its own that no role has by itself (recommended), or everyone who may operate?
  A second person for commands that the model marks, or never?
- Where: only against the simulator of `serve --simulate` in the whole phase (D-010, recommended). A real
  device would be a decision of its own later, with a list of what must be true before.
- What an interlock in the model is called: it only holds back a command here and never replaces one in
  the PLC (recommended wording: "condition", not "interlock").

**Answered** on 2026-12-29: on and off only (D-070), a permission of its own and no second person (D-071),
the simulator only (D-072), `condition` (D-073).

**Done when:** check.sh is clean; the answers are lines in DECISIONS.md; push.

**Out of scope:** Any code.
