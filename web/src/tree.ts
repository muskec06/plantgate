// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The units of the plant, each with the screen that shows it.

import { type Alarm, type Plant, PRIORITIES, isOn } from "./api.js";
import { h } from "./dom.js";
import { mark as sign } from "./mark.js";
import { toPast, toScreen } from "./route.js";
import { t } from "./text.js";

/** More units than this inside one unit are folded. */
const FOLD = 8;

/** The screen of a unit, or of the nearest unit around it that has one. */
export function screenOf(plant: Plant, id: string): string | undefined {
  for (let at = id; at !== ""; at = at.slice(0, Math.max(0, at.lastIndexOf("/")))) {
    if (plant.screens.some((s) => s.id === at)) return at;
  }
  return plant.screens[0]?.id;
}

/** With `past` its ways lead to the moment that is shown. */
export function tree(plant: Plant, alarms: Alarm[], here: string, past = false): HTMLElement {
  const on = alarms.filter(isOn);
  const link = (screen: string, label: string, inside: Alarm[]) => {
    const worst = PRIORITIES.find((p) => inside.some((a) => a.priority === p));
    const mark = worst && h("span", { class: `mark some ${worst}`, title: `${t(worst)}: ${inside.length}` }, sign(worst, true), String(inside.length));
    const at: Record<string, string> = screen === here ? { "aria-current": "page" } : {};
    return h("a", { href: past ? toPast(screen) : toScreen(screen), ...at }, h("span", {}, label), mark);
  };
  const children = (parent: string) =>
    plant.units.filter((u) => u.id.slice(0, Math.max(0, u.id.lastIndexOf("/"))) === parent);
  const branch = (parent: string): HTMLElement[] =>
    children(parent).map((unit) => {
      const inside = on.filter((a) => a.id.startsWith(`${unit.id}/`));
      const name = unit.id.slice(unit.id.lastIndexOf("/") + 1);
      const label = unit.label === "" ? name : `${name} ${unit.label}`;
      const own = screenOf(plant, unit.id);
      const more = branch(unit.id);
      // only a unit with a screen of its own is "here"
      const item = h("li", {}, own === undefined ? label : link(own, label, inside));
      if (own !== unit.id) item.querySelector("a")?.removeAttribute("aria-current");
      if (more.length > FOLD) {
        const open = here.startsWith(`${unit.id}/`);
        item.append(h("details", { open, "data-id": unit.id }, h("summary", {}, `${more.length} ${t("inside")}`), h("ul", {}, ...more)));
      } else if (more.length > 0) {
        item.append(h("ul", {}, ...more));
      }
      return item;
    });
  const top = plant.screens.filter((s) => !plant.units.some((u) => u.id === s.id));
  const items = top.map((s) => h("li", {}, link(s.id, t("overview"), on)));
  return h("ul", {}, ...items, ...branch(""));
}
