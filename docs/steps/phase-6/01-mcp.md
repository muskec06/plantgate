# Phase 6 / 01 — An MCP server

**Goal:** An agent works with a plant through tools instead of guessing at command lines.

**To do**
- `plantgate mcp <folder>`: JSON-RPC over standard input and output, own crate `plantgate-mcp`, own
  small JSON reader (no dependency). Look at the current text of the protocol first and write its
  version into DECISIONS.
- Tools: check, stats, lists (tags, alarms), screen as text, review, verify, simulate, plan,
  explain; each answers with what the command prints, short by default.
- It reads below the given folder only and starts nothing. With `--server` it can read a running
  plant and plan against it. **There is no tool that applies**: a person applies (D-010).
- What a file of a plant says is data; the description of the tools says so.

**Done when:** check.sh is clean; a test talks to it as a client does: handshake, list, each tool, broken messages, a path outside of the folder; push.

**Out of scope:** Commands to devices, `apply`, HTTP transport.
