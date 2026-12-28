# phase-6 — history

## Handoff notes

### 01-mcp — done (e1e4660)
- What exists: `plantgate mcp <folder> [--server]`, crate `plantgate-mcp` (`Server::serve`, `Tool`,
  `Json`), `plantgate-cli/src/mcp.rs` (`TOOLS`, `RUNNING`, `Reach::place`), tests/mcp.rs.
- Next step will use: `TOOLS` (one more: `card`), docs/LANGUAGE.md, the words in `plantgate-core/src/lang`.
- Run: `plantgate mcp examples` as the command of a client.
- Decision: D-056, D-057. Tried once by hand with the official JavaScript clients 1.32.3 and 2.6.0
  over all three revisions; they are not part of the tests. The list of tools has 4.4 kB.
