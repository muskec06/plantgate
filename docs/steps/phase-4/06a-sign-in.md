# Phase 4 / 06a — Sign-in and roles

**Goal:** It is known who acts, and only those who may can do it.

**To do**
- Users in a file next to the history: name, role (`view`, `operate`, `admin`), password hash
  (argon2 from RustCrypto, MIT or Apache-2.0, own DECISIONS line). `plantgate user add|remove|list`.
- Session cookie (`HttpOnly`, `SameSite=Strict`), idle and total limits, sign out, slower answers
  after wrong passwords, all of it in the journal. Acknowledging and shelving need `operate`.
- Without users the server stays as it is: loopback only.
- The server stays on loopback; listening on a network is step 06b.

**Done when:** check.sh is clean; tests for every address and role, wrong and old sessions; push.

**Out of scope:** Directory services, single sign-on, commands to devices.
