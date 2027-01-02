// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// What this browser remembers.

import { LANGUAGES, type Language } from "./text.js";

export const THEMES = ["auto", "light", "dark"] as const;
export type Theme = (typeof THEMES)[number];

// a browser may forbid storage; then nothing is remembered
function read(key: string): string | null {
  try {
    return localStorage.getItem(`stationowl.${key}`);
  } catch {
    return null;
  }
}

export function remember(key: "language" | "theme" | "name" | "motion", value: string): void {
  try {
    localStorage.setItem(`stationowl.${key}`, value);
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

const calm = matchMedia("(prefers-reduced-motion: reduce)");

/** Whether drawings may move: what was chosen here, or else what the system wants. */
export function motion(): boolean {
  const stored = read("motion");
  return stored === null ? !calm.matches : stored === "on";
}

/** Nothing moves while the values stand still: no connection, or a pause. */
let alive = false;

/** Puts motion on the drawings, or takes it away. */
export function applyMotion(now = alive): void {
  alive = now;
  const wanted = motion() && alive ? "on" : "off";
  document.documentElement.dataset["motion"] = wanted;
  for (const host of document.querySelectorAll<HTMLElement>(".screen")) host.dataset["motion"] = host.dataset["still"] === undefined ? wanted : "off";
}
calm.addEventListener("change", () => applyMotion());

/** Tells the drawings whether their values are old because nobody hears the plant. */
export function applyOld(old: boolean): void {
  for (const element of [document.documentElement, ...document.querySelectorAll<HTMLElement>(".screen")]) {
    element.toggleAttribute("data-old", old);
  }
}
