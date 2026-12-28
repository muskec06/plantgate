# Phase 4 / 01 — Web build and application shell

**Goal:** `plantgate serve` answers a browser with a page that shows what the plant consists of.

**To do**
- `web/`: strict TypeScript, compiled by `tsc` alone to ES modules in `web/dist/`; no bundler, no
  framework, nothing loaded at runtime. `web/dist/` is committed and embedded with
  `include_str!`, so building the binary needs no Node (D-044). TypeScript is pinned in
  `web/package-lock.json`; `check.sh` compiles again and fails when `dist` is out of date.
- Shell: bar with the plant's name, connection state and counters of alarms by priority; unit
  tree; place for a screen. Addresses in the fragment (`#/screen/HPU`), so that every view can be
  linked and the back button works. Keyboard and screen reader can reach everything.
- Light and dark after the system, with a switch. Texts in one table per language from the start.
- `/` serves the page, the list of addresses moves to `/api`. Content security policy: scripts
  and styles from the server itself only.
- `scripts/browser-test.js` (Playwright): the page of every example against `--simulate`; no
  error in the console. In CI as its own job.

**Done when:** check.sh is clean; the browser test passes here and in CI; pictures in light and
dark looked at; push.

**Out of scope:** Live values in screens, faceplates, trends, sign-in.
