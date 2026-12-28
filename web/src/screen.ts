// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// A process screen. It lives in a shadow tree, so its styles and those of the page do not meet.

import { type Screen, getText } from "./api.js";

let sheet: Promise<CSSStyleSheet> | undefined;

function style(): Promise<CSSStyleSheet> {
  sheet ??= getText("/app/screen.css").then((text) => new CSSStyleSheet().replace(text));
  // a failure is not kept
  sheet.catch(() => (sheet = undefined));
  return sheet;
}

export async function screenView(screen: Screen): Promise<HTMLElement> {
  const [css, text] = await Promise.all([style(), getText(`${screen.svg}?style=0`)]);
  const host = document.createElement("div");
  host.className = "screen";
  // the styles inside follow the page
  host.dataset["theme"] = document.documentElement.dataset["theme"] ?? "light";
  const root = host.attachShadow({ mode: "open" });
  root.adoptedStyleSheets = [css];
  const drawing = new DOMParser().parseFromString(text, "image/svg+xml").documentElement;
  root.append(document.importNode(drawing, true));
  return host;
}
