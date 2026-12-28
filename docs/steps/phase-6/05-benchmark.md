# Phase 6 / 05 — Size against hand-made projects

**Goal:** An honest comparison of what an author writes.

**To do**
- For the three examples: the size of the `.plant` source against the size of what an author of a
  usual project keeps by hand (tag list, alarm list, screens as SVG, translations), all made by
  plantgate itself so that both sides hold the same plant. Say this plainly beside the numbers.
- No product of somebody else is named or measured unless its files may be used for that.
- The same for a change: lines touched for one more pump on both sides.

**How it is counted:** screens are plain text with one line for each element, which is less than any
drawing format needs, and equal units count once, as a tool with templates would have it. The larger
number without that stands beside it. Translations count on the written side only.

**Done when:** check.sh is clean; `results/size.json` and a README table by script; push.

**Out of scope:** Claims about other products.
