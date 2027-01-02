// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// All that is known about one piece of equipment, or about one value of a unit.

import { type Alarm, type Plant, type Tag, getJson } from "./api.js";
import { Chart, type Limit, type Slot } from "./chart.js";
import { commandPanel } from "./command.js";
import { h } from "./dom.js";
import { servicesOf } from "./maintenance.js";
import { mark } from "./mark.js";
import { toTrend } from "./route.js";
import { type Then, trendDue } from "./past.js";
import { photo } from "./photo.js";
import { type Key, number, t, time } from "./text.js";

export interface Value {
  tag: string;
  value: number | null;
  text: string;
  quality: "good" | "bad" | "offline" | "none";
  time: number;
}

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

/** What a click on something opens: the equipment, or the value itself where there is none. */
export function subject(plant: Plant, id: string): string | undefined {
  if (plant.equipment.some((e) => e.id === id)) return id;
  const tag = plant.tags.find((x) => x.id === id);
  if (!tag) return undefined;
  return plant.equipment.some((e) => e.id === tag.owner) ? tag.owner : tag.id;
}

/** A raw value as the server writes it. */
export function show(tag: Tag, value: number): string {
  return tag.states ? (tag.states[value] ?? String(value)) : `${number(value, tag.digits ?? 0)} ${tag.unit ?? ""}`.trim();
}

export function limitsOf(plant: Plant, tag: Tag): Limit[] {
  return plant.alarms.flatMap((a) => (a.tag === tag.id && a.limit !== undefined ? [{ value: a.limit, priority: a.priority }] : []));
}

/** The least that a scale shows, so that noise does not look like a storm. */
export function leastHeight(tag: Tag): number {
  return ((tag.high ?? 0) - (tag.low ?? 0)) * 0.05 || 10 ** -(tag.digits ?? 0);
}

/** Between the innermost limits of its alarms, or nothing where there is none. */
export function normal(plant: Plant, tag: Tag): [number, number] | undefined {
  const side = (which: string) => plant.alarms.flatMap((a) => (a.tag === tag.id && a.side === which && a.limit !== undefined ? [a.limit] : []));
  const [below, above] = [side("below"), side("above")];
  if (below.length + above.length === 0) return undefined;
  const range = [Math.max(...(below.length > 0 ? below : [tag.low ?? -Infinity])), Math.min(...(above.length > 0 ? above : [tag.high ?? Infinity]))] as [number, number];
  return range[0] < range[1] && range.every(Number.isFinite) ? range : undefined;
}

/** Puts a new gauge in place; the needle that is there glides. */
export function turnNeedle(place: HTMLElement, next: HTMLElement | null): void {
  const [was, is] = [place, next].map((x) => x?.querySelector<HTMLElement>(".needle"));
  if (was && is) was.style.left = is.style.left;
  else if (next) place.replaceChildren(next);
}

/** Where the value stands in its range, with the limits of its alarms and what is normal. */
export function gauge(plant: Plant, tag: Tag, value: number | null): HTMLElement | null {
  const { low, high } = tag;
  if (low === undefined || high === undefined) return null;
  const at = (v: number) => `${Math.min(Math.max((v - low) / (high - low), 0), 1) * 100}%`;
  const bar = h("div", { class: "gauge", "aria-hidden": "true" });
  const add = (name: string, left: string) => {
    const part = h("span", { class: name });
    part.style.left = left;
    bar.append(part);
  };
  const usual = normal(plant, tag);
  if (usual) {
    add("usual", at(usual[0]));
    (bar.lastElementChild as HTMLElement).style.right = `calc(100% - ${at(usual[1])})`;
  }
  for (const limit of limitsOf(plant, tag)) add(`limit ${limit.priority}`, at(limit.value));
  if (value !== null) add("needle", at(value));
  return h("div", {}, bar, h("div", { class: "ends" }, h("span", {}, show(tag, low)), h("span", {}, show(tag, high))));
}

export interface Faceplate {
  element: HTMLElement;
  alarms(alarms: Alarm[]): void;
  /** Stops asking the server. */
  close(): void;
}

export function faceplate(plant: Plant, id: string, close: () => void, then?: Then): Faceplate {
  const equipment = plant.equipment.find((e) => e.id === id);
  const tags = plant.tags.filter((x) => (equipment ? x.owner === id : x.id === id));
  const name = id.slice(id.lastIndexOf("/") + 1);
  const label = equipment?.label || tags[0]?.label || "";
  const list = h("ul", { class: "plain" });
  const parts = tags.map((tag) => {
    const now = h("div", { class: "now" });
    const bar = h("div");
    const chart = new Chart();
    const trend = h("div", {}, chart.element);
    const more = h("a", { href: toTrend([tag.id], HOUR) }, t("trend"));
    // from there on, as far as the moment has come
    if (then) more.addEventListener("click", () => (more.href = toTrend([tag.id], HOUR, then.at())));
    const source = tag.source === undefined ? null : h("p", { class: "source" }, tag.source);
    const short = tag.id.slice(tag.id.lastIndexOf("/") + 1);
    return { tag, now, bar, trend, chart, element: h("section", {}, h("h3", {}, tag.label === "" ? short : `${short} ${tag.label}`), now, bar, trend, more, source) };
  });
  // nobody can command the past
  const commands = then ? undefined : commandPanel(plant, id);
  const picture = equipment?.photo ? photo(id, label === "" ? name : `${name} ${label}`) : null;
  const upkeep = h("div");
  const title = h("h2", { id: "faceplate", tabindex: "-1" }, label === "" ? name : `${name} ${label}`);
  const element = h(
    "aside",
    { class: "faceplate", "aria-labelledby": "faceplate" },
    h("button", { type: "button", class: "close", "aria-label": t("close"), title: t("close"), click: close }, "×"),
    title,
    h("p", { class: "source" }, id),
    list,
    commands?.element,
    ...parts.map((p) => p.element),
    tags.length === 0 ? h("p", {}, t("noValues")) : null,
    upkeep,
    picture?.element,
  );
  // wherever the focus is: after a click on the screen it is not in here
  const escape = (event: KeyboardEvent) => {
    // first out of a large photo, then of a command that waits to be confirmed
    if (event.key === "Escape" && !picture?.large() && !commands?.giveUp()) close();
  };
  document.addEventListener("keydown", escape);

  let open = true;
  const values = async () => {
    const answer = then ? [...then.values.values()] : (await getJson<{ values: Value[] }>(`/api/values?of=${encodeURIComponent(id)}`)).values;
    for (const value of answer) {
      const part = parts.find((p) => p.tag.id === value.tag);
      if (!part) continue;
      const text = value.value === null ? "—" : show(part.tag, value.value);
      const { quality } = value;
      part.now.replaceChildren(h("strong", { class: quality === "good" ? "" : "old" }, text));
      if (quality !== "good" && !(then && quality === "none")) part.now.append(h("span", { class: "trouble" }, t(quality)));
      if (value.time > 0) part.now.append(h("time", {}, time(value.time)));
      turnNeedle(part.bar, gauge(plant, part.tag, value.value));
    }
  };
  const trends = () =>
    Promise.all(
      parts.map(async ({ tag, trend, chart }) => {
        const to = Math.round(then?.at() ?? Date.now());
        let from = to - HOUR;
        const ask = async () =>
          (await getJson<{ slots: Slot[] }>(`/api/history?tag=${encodeURIComponent(tag.id)}&from=${from}&to=${to}&points=240`)).slots;
        try {
          let slots = await ask();
          const first = Math.min(slots[0]?.time ?? from, to - MINUTE);
          if (first > from + HOUR / 10) {
            // the history is young: what there is, large
            from = first;
            slots = await ask();
          }
          const one = { name: tag.id, colour: 1, slots, show: (v: number) => show(tag, v) };
          const height = tag.states ? 30 + tag.states.length * 18 : 110;
          const frame = { from, to, width: Math.max(trend.clientWidth, 200), height, least: leastHeight(tag), limits: limitsOf(plant, tag) };
          chart.draw([one], { ...frame, ...(tag.states ? { states: tag.states } : {}) });
          if (!chart.element.isConnected) trend.replaceChildren(chart.element);
        } catch {
          trend.replaceChildren(h("p", { class: "source" }, t("noHistory")));
        }
      }),
    );
  const services = async () => {
    const found = await servicesOf(id);
    upkeep.replaceChildren(...(found === null ? [] : [found]));
  };
  void (async () => {
    const due = then && trendDue(then);
    for (let turn = 0; open; turn++) {
      try {
        await values();
        if (due ? due() : turn % 5 === 0) await trends();
        // it changes once a day, or when somebody writes it down
        if (!then && turn % 30 === 0 && equipment && plant.services) await services();
      } catch {
        // the bar says that the connection is lost
      }
      await (then?.next() ?? new Promise((done) => window.setTimeout(done, 1000)));
    }
  })();
  // a keyboard goes on from here
  window.setTimeout(() => title.focus({ preventScroll: true }));

  return {
    element,
    alarms(alarms) {
      const own = alarms.filter((a) => tags.some((x) => x.id === a.tag));
      list.replaceChildren(...own.map((a) => h("li", { class: `some ${a.priority}` }, mark(a.priority, true), `${a.text}: ${t(a.state as Key)}`)));
    },
    close() {
      document.removeEventListener("keydown", escape);
      commands?.close();
      open = false;
    },
  };
}
