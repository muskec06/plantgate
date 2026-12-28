# Phase 5 / 03b — What a change does to the running plant

**Goal:** `plantgate plan` knows what is going on in the plant, not only what is written.

**To do**
- `plantgate plan <new> --server <address>`: compares with the plant that a server runs.
  The server hands its model out as text (`GET /api/model`, only when signed in where there are
  users), kept from the start: the files may have changed since.
- The command line signs in for that (`--user`, the password from the terminal, never from the
  arguments); step 04 needs the same.
- Alarms that are active or shelved now and would vanish stand first.
- `--csv` for `plan`; screens whose picture changes are named.

**Done when:** check.sh is clean; a test against a served simulator; push.

**Out of scope:** Doing it.
