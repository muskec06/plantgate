# Phase 6 / 06 — A playground in the browser

**Goal:** Somebody tries the language without installing anything.

**To do**
- Core, simulator, layout and svg as WebAssembly (`wasm32-unknown-unknown`, own small interface, no
  wasm-bindgen unless it saves much: D-003), one page: text on the left, screen on the right,
  mistakes with their place, the simulator running.
- One folder of static files that works from any address without a server of ours; its size is measured.
- **Publishing it is the user's decision**; until then it is built and tested in CI only.

**Done when:** check.sh is clean; browser tests: type a mistake, correct it, trip a pump, see the alarm; push.

**Out of scope:** Accounts, saving, sharing.
