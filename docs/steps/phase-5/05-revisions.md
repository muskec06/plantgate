# Phase 5 / 05 — Revisions and the audit trail

**Goal:** It can be shown who changed what and when, and that nobody has changed it since.

**To do**
- Every applied model is kept with number, time, person, reason and the hash of the one before;
  `plantgate revisions <folder>` lists and checks the chain, `plan` compares any two of them.
- Decide and write down what "signed" means: a hash chain shows a later change only if its end is
  kept elsewhere; a signature needs a key that somebody guards. Ask the user if keys are wanted.
- The journal is chained in the same way; `plantgate history --check`.
- A page with revisions and their plans for the role admin.

**Done when:** check.sh is clean; tests: a changed, a missing and a swapped file are found; push.

**Out of scope:** Approval by several people, archives elsewhere.
