# Phase 5 / 00 — Listening on a network (moved from phase 4 / 06b)

**Goal:** The page can be opened from another computer, by those who may.

**Answered on 2026-12-28 by the user: a), loopback only and a tunnel (D-052). Nothing to build;
the rest of this page stands for the case that the answer changes.**

**Needed the user's answer first (safety scope):** may the server listen on a network, and how?
- a) not at all: loopback only, reached through a tunnel (SSH, VPN), as it is now
- b) behind a proxy that does TLS (nginx, Caddy): the server learns the name it is reached by
- c) TLS of its own (rustls, MIT or Apache-2.0): certificate files as options

**To do (b or c)**
- `--listen <address>` works only with at least one user; `--name <host>` for the Host and Origin
  checks; the `Secure` flag of the cookie; limits per address instead of for all.
- The journal names the address of a wrong password.

**Done when:** check.sh is clean; tests for a wrong Host, a wrong Origin and a server without
users that refuses to listen; push.

**Out of scope:** Directory services, single sign-on, commands to devices.
