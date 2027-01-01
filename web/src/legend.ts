// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// What the lines of an electrical screen mean, and that they are no proof.

import { h } from "./dom.js";
import { t } from "./text.js";

/** A piece of line, drawn as in crates/stationowl-svg/src/style.css, and what it means. */
function entry(sample: string, word: string): HTMLElement {
  const text = `<svg xmlns="http://www.w3.org/2000/svg" width="40" height="19" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">${sample}</svg>`;
  const svg = new DOMParser().parseFromString(text, "image/svg+xml").documentElement;
  return h("span", {}, document.importNode(svg, true), word);
}

/** The legend for a drawing, or nothing where it has no lines that carry power. */
export function legend(drawing: SVGSVGElement): HTMLElement | undefined {
  if (drawing.querySelector(".pipe.power") === null) return undefined;
  return h(
    "div",
    { class: "legend" },
    entry(`<path stroke-width="4" d="M0 9H40"/>`, t("voltLive")),
    entry(`<path stroke-dasharray="7 7" d="M0 9H40"/>`, t("voltDead")),
    entry(`<path stroke-width="1.5" stroke-dasharray="14 4 2 4" d="M0 2H40"/><path d="M20 2v7M13 9h14M16 13h8M19 17h2"/>`, t("voltEarthed")),
    entry(`<path stroke-dasharray="1 6" stroke-linecap="round" d="M1 9H11M29 9H40"/><circle cx="20" cy="9" r="7.5" stroke-width="1.5"/><text x="20" y="13" stroke="none" fill="currentColor" font-size="12" text-anchor="middle">?</text>`, t("voltUnknown")),
    h("strong", {}, t("voltNoProof")),
  );
}
