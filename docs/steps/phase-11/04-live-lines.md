# Phase 11 / 04 — Live and dead lines

**Goal:** One look at the single-line screen says what has voltage.

**To do**
- From switch positions and measured voltages: live, dead, earthed, unknown. What a device measures counts more than
  what positions suggest; a position that is not `good` gives `unknown`, never `dead`.
- Shown by more than colour (dashed, a sign for earth), in light and dark, in print and as text (`render --text`).
- Busbars are drawn as busbars. Decide whether electrical screens run from top to bottom.
- The page says that this is a picture and no proof that something is dead: test before touching.

**Out of scope:** Anything that switches; a topology check as an interlock (D-073).

**Done when:** every combination of two feeders and a coupler is right in a test; browser test; push.
