# Phase 5 / 05 — Revisions and the audit trail

**Goal:** It can be shown who changed what and when, and that nobody has changed it since.

**To do**
- Every applied model is kept with number, time, person, reason and the hash of the one before;
  `plantgate revisions <folder>` lists and checks the chain, `plan` compares any two of them.
- Decide and write down what "signed" means: a hash chain shows a later change only if its end is
  kept elsewhere; a signature needs a key that somebody guards. Ask the user if keys are wanted.
- The journal is chained in the same way; `plantgate history --check`.
- A page with revisions and their plans for the role admin.

**What it can show (D-055):** every file holds the hash of the one before it, so one that is
changed, missing or swapped shows. Nothing vouches for the last file, and whoever can write into the
folder can write a whole new chain: only a hash that is kept elsewhere shows that. A signature would
need a key that somebody guards outside of this computer; it is not made and nothing here is called
signed. The page shows revisions to everybody who may look, not to admins only: a shift should see
why its plant looks different.

**Done when:** check.sh is clean; tests: a changed, a missing and a swapped file are found; push.

**Out of scope:** Approval by several people, archives elsewhere.
