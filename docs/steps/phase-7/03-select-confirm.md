# Phase 7 / 03 — Select, confirm, look

**Goal:** No command by one slip of a finger.

**To do**
- Select, then confirm within a time, by the same session; one command at a time for an equipment.
- `plantgate-command send` refuses every command with a condition (step 02): replace that by the look.
- It reads the plant from a path: make sure that it is the one that runs (`plantgate apply` may have changed it).
- Conditions are looked at twice, with fresh values; an old or bad value holds back.
- Afterwards the state is read; without the expected effect in time the command is told as failed.

**Done when:** check.sh is clean; tests for each way it can go wrong: too late, another session, value lost in between; push.

**Out of scope:** Sequences of commands.
