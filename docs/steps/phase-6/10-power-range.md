# Phase 6 / 10 — A range that the power exceeds

**Goal:** `review` tells when more power can flow than a power measure can show. Agents noticed it in the
runs of 08 and 09 (inverters of 1850 kW before a meter that ends at 1750 kW); `review` did not.

**To do**
- R1013: the range against the `rated` of the equipment itself, or against the sum of all inverters and
  generators whose only way out leads through the meter, breaker or node that has the measure.
- Silent where nobody can tell: another way out, no `rated`. A minus counts as the other direction.
- `plantgate explain`, LANGUAGE.md, CARD.md, golden test; the brief of `change-solar-plant`.
- The interim report (four steps since the last one).

**Done when:** check.sh is clean; the solar plant of the task is told, no other plant in the repo; push.

**Out of scope:** The same for flow and current.
