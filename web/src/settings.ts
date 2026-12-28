// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// What this browser remembers.

import { LANGUAGES, type Language } from "./text.js";

export const THEMES = ["auto", "light", "dark"] as const;
export type Theme = (typeof THEMES)[number];

// a browser may forbid storage; then nothing is remembered
function read(key: string): string | null {
  try {
    return localStorage.getItem(`plantgate.${key}`);
  } catch {
    return null;
  }
}

export function remember(key: "language" | "theme" | "name", value: string): void {
  try {
    localStorage.setItem(`plantgate.${key}`, value);
  } catch {
    // see above
  }
}

export function language(): Language {
  const wanted = read("language") ?? navigator.language.slice(0, 2);
  return wanted in LANGUAGES ? (wanted as Language) : "en";
}

/** Who acts, as long as there is no sign-in (D-042). */
export function userName(): string {
  return read("name") ?? "";
}

export function theme(): Theme {
  const stored = read("theme");
  return THEMES.find((name) => name === stored) ?? "auto";
}

const system = matchMedia("(prefers-color-scheme: dark)");

/** Puts light or dark on the page, and again when the system changes. */
export function applyTheme(): void {
  const wanted = theme();
  const dark = wanted === "auto" ? system.matches : wanted === "dark";
  const name = dark ? "dark" : "light";
  document.documentElement.dataset["theme"] = name;
  for (const host of document.querySelectorAll<HTMLElement>(".screen")) host.dataset["theme"] = name;
}
system.addEventListener("change", applyTheme);
