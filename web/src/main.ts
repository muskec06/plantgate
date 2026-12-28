// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The page: a bar, the units, and one view. The view is in the address, #/screen/HPU.

import { type Alarm, type Plant, PRIORITIES, getJson, isOn } from "./api.js";
import { h } from "./dom.js";
import { Link } from "./link.js";
import { type ScreenView, screenView } from "./screen.js";
import { THEMES, applyTheme, language, remember, theme } from "./settings.js";
import { LANGUAGES, setLanguage, t } from "./text.js";
import { tree } from "./tree.js";

let plant: Plant | undefined;
let alarms: Alarm[] = [];
let connected = false;
/** Counts the views, so that a slow answer does not replace a newer one. */
let turn = 0;
let shown: ScreenView | undefined;

const skip = h("a", { class: "skip", href: "#view" });
const bar = h("header", { class: "bar" });
const nav = h("nav", { class: "tree" });
const view = h("main", { class: "view", id: "view", tabindex: "-1" });
skip.addEventListener("click", (event) => {
  // the fragment belongs to the views
  event.preventDefault();
  view.focus();
});

function here(): string {
  const match = /^#\/screen\/(.+)$/.exec(location.hash);
  try {
    return match?.[1] === undefined ? (plant?.screens[0]?.id ?? "") : decodeURIComponent(match[1]);
  } catch {
    return "";
  }
}

function choice(label: string, now: string, options: [string, string][], pick: (value: string) => void): HTMLElement {
  const all = options.map(([value, text]) => h("option", { value, selected: value === now }, text));
  const change = (event: Event) => pick((event.target as HTMLSelectElement).value);
  return h("select", { "aria-label": label, title: label, change }, ...all);
}

function drawBar(): void {
  const counts = PRIORITIES.map((priority) => {
    const n = alarms.filter((a) => isOn(a) && a.priority === priority).length;
    const sign = n > 0 ? "▲" : "△";
    return h("li", { class: `count ${priority}${n > 0 ? " some" : ""}` }, `${sign} ${n} ${t(priority)}`);
  });
  const link = connected ? h("span", { class: "link" }, t("connected")) : h("span", { class: "link lost" }, t("lost"));
  bar.replaceChildren(
    h("h1", {}, plant?.label || "plantgate"),
    h("div", { role: "status" }, link),
    h("ul", { class: "counts", "aria-label": t("alarms") }, ...counts),
    h("span", { class: "space" }),
    choice(t("language"), language(), Object.entries(LANGUAGES), (value) => {
      remember("language", value);
      draw();
    }),
    choice(t("theme"), theme(), THEMES.map((name) => [name, t(name)]), (value) => {
      remember("theme", value);
      applyTheme();
    }),
  );
}

function drawTree(): void {
  nav.setAttribute("aria-label", t("units"));
  if (plant) nav.replaceChildren(tree(plant, alarms, here()));
}

async function drawView(): Promise<void> {
  if (!plant) return;
  const mine = ++turn;
  const screen = plant.screens.find((s) => s.id === here());
  document.title = `${screen?.title ?? "plantgate"}${plant.label ? ` – ${plant.label}` : ""}`;
  let content: HTMLElement;
  let next: ScreenView | undefined;
  try {
    next = screen && (await screenView(plant, screen));
    content = next?.element ?? h("p", {}, t("missing"));
  } catch (error) {
    content = h("p", { role: "alert" }, `${t("failed")} ${String(error)}`);
  }
  if (mine !== turn) return;
  shown = next;
  view.replaceChildren(content);
  // its first message brings the screen up to date
  link.open(next && screen?.id);
}

function draw(): void {
  setLanguage(language());
  skip.textContent = t("skip");
  drawBar();
  drawTree();
  void drawView();
}

/** Asks again for the alarms; several changes at once become one question. */
let asking = false;
let again = false;
async function readAlarms(): Promise<void> {
  if (asking) {
    again = true;
    return;
  }
  asking = true;
  do {
    again = false;
    try {
      alarms = (await getJson<{ alarms: Alarm[] }>("/api/alarms")).alarms;
      drawBar();
      drawTree();
    } catch {
      // the link notices and asks again when the server is back
    }
  } while (again);
  asking = false;
}

const link = new Link({
  state(now) {
    // the plant may be another one after a restart
    if (now && !connected) void start();
    connected = now;
    view.classList.toggle("old", !now);
    drawBar();
  },
  alarms: () => void readAlarms(),
  draw: (parts) => shown?.draw(parts),
});

async function start(): Promise<void> {
  try {
    plant = await getJson<Plant>("/api/plant");
    draw();
  } catch {
    // see above
  }
}

applyTheme();
setLanguage(language());
document.body.replaceChildren(skip, bar, nav, view);
view.append(h("p", {}, t("loading")));
drawBar();
addEventListener("hashchange", () => {
  drawTree();
  void drawView();
});
link.open(undefined);
