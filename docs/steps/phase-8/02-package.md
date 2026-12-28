# Phase 8 / 02 — A package to install

**Goal:** One archive for Linux that works without Rust, Node or a network.

**To do**
- `scripts/package.sh`: a static binary, licence and notices of the dependencies, a systemd unit that runs
  without rights it does not need, an example; `SHA256SUMS`.
- An install script that says what it does, and one that removes it without the data.
- Built and tried in CI; nothing is published.

**Done when:** check.sh is clean; CI installs it in an empty container and reads a value; push.

**Out of scope:** Windows, publishing.
