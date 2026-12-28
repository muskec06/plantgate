# phase-4 — history

## Handoff notes

### 01-shell — done (1aec422)
- What exists: `web/src/` (`main.ts`, `tree.ts`, `screen.ts` in a shadow tree, `link.ts`, `text.ts`
  en/tr, `settings.ts`), `scripts/web.sh`, `scripts/browser-test.js` (own CI job);
  `plantgate-web::page`, `plantgate_svg::{plain_svg, page_style}`; `/api` lists the addresses.
- Next step will use: `Link`, `screenView`, `stream` in `plantgate-web`, `svg::draw`.
- Run: `cargo build -q && node scripts/browser-test.js /tmp`
- Decision: a screen is drawn once per visit and does not move yet; TypeScript 7.1.2 pinned.
