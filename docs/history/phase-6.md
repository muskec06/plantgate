# phase-6 — history

## Handoff notes

### 01-mcp — done (e1e4660)
- What exists: `plantgate mcp <folder> [--server]`, crate `plantgate-mcp` (`Server::serve`, `Tool`,
  `Json`), `plantgate-cli/src/mcp.rs` (`TOOLS`, `RUNNING`, `Reach::place`), tests/mcp.rs.
- Next step will use: `TOOLS` (one more: `card`), docs/LANGUAGE.md, the words in `plantgate-core/src/lang`.
- Run: `plantgate mcp examples` as the command of a client.
- Decision: D-056, D-057. Tried once by hand with the official JavaScript clients 1.32.3 and 2.6.0
  over all three revisions; they are not part of the tests. The list of tools has 4.4 kB.

### 02-language-card — done (67c00d1)
- What exists: docs/CARD.md, `plantgate card`, the tool `card`, `plantgate-cli/tests/card.rs`.
- Next step will use: `plantgate verify --csv`, `review`, `tags --csv`, `alarms --csv`, `card`.
- Run: `cargo run -q -p plantgate-cli -- card`
- Decision: D-058. Tokens are not told: they differ between models; the README has words and bytes.
- Open: whether an agent writes a correct plant with it is measured in step 04.
