# Phase 5 / 02 — Requirements as tests

**Goal:** What the plant must do stands beside the model and is checked by one command.

**To do**
- `*.req` in the plant's folder, read by the parser of scenarios: `requirement HPU-01 "Pressure is
  held when a pump fails"` + indented lines: a scenario in place, `expect` and `reach` as they are,
  and static ones: `alarm on HPU/PT1 below 100 bar within 3 s`, `screen HPU shows HPU/PT1`.
- `plantgate verify <path>`: one line for each requirement (met, not met with the first place, not
  testable), summary, exit code; `--csv`. All of them in parallel.
- From step 01: in every scenario, more than ten alarms within a minute are a finding.
- `source "Specification 4.2"` as free text, so that a list goes back to the document.

**Done when:** check.sh is clean; the hydraulic unit has a dozen requirements, one of them
broken in a test; push.

**Out of scope:** Import from Word, Excel or a requirements tool.
