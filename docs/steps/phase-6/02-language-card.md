# Phase 6 / 02 — A language card

**Goal:** An agent that has never seen the language writes a correct plant with one page in its prompt.

**To do**
- `docs/CARD.md`, printed by `plantgate card` and offered by the MCP server: every statement once,
  the kinds, the templates, the mistakes that happen most. At most 150 lines.
- A test compiles every example in it and finds every word of the language in it, so that it cannot
  fall behind the parser.
- Its size in words and bytes is written by a script; tokens differ from model to model and are
  only named together with the counter that was used.

**Done when:** check.sh is clean; the test fails when a statement is added to the parser but not to the card; push.

**Out of scope:** A tutorial.
