// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// What has happened: every change of an alarm or a station, newest first.

import { type Alarm, type Plant, getJson } from "./api.js";
import { type AlarmView, alarmTabs } from "./alarms.js";
import { h } from "./dom.js";
import { toMaintenance, toScreen } from "./route.js";
import { type Key, t, time, told } from "./text.js";
import { screenOf } from "./tree.js";

interface Entry {
  time: number;
  subject: string;
  change: keyof typeof CHANGES;
  value?: number;
  by?: string;
  shelved_until?: number;
}

/** What happened, in other words than the state an alarm is in afterwards. */
const CHANGES = {
  raised: "raised",
  returned: "over",
  acknowledged: "acknowledged",
  shelved: "wasShelved",
  unshelved: "unshelved",
  lost: "lost",
  found: "found",
  signed_in: "signedIn",
  signed_out: "signedOut",
  refused: "refusedPassword",
  removed: "removed",
  applied: "applied",
  served: "servedThen",
  taken_back: "entryTakenBack",
} as const satisfies Record<string, Key>;

/** Entries asked for at once. */
const MOST = 100;
const HOUR = 3_600_000;
const WINDOWS: [number, Key][] = [[1, "hour"], [24, "day"], [7 * 24, "week"], [30 * 24, "month"]];

export function journalView(plant: Plant): AlarmView {
  const texts = new Map(plant.alarms.map((a) => [a.id, a]));
  const tabs = h("div");
  const hours = h("select", { "aria-label": t("window") }, ...WINDOWS.map(([n, key]) => h("option", { value: String(n), selected: n === 24 }, t(key))));
  const find = h("input", { type: "search", "aria-label": t("find"), placeholder: t("find") });
  const csv = h("a", { class: "button", download: "journal.csv" }, "CSV");
  const older = h("button", { type: "button" }, t("older"));
  const body = h("tbody");
  const note = h("p", { role: "status" });
  const heads = [t("time"), t("change"), t("alarm"), t("place"), t("by")];
  const table = h("table", { class: "alarms" }, h("thead", {}, h("tr", {}, ...heads.map((x) => h("th", { scope: "col" }, x)))), body);

  let from = 0;
  let oldest = 0;
  /** What is shown of the oldest moment, because it is asked for again. */
  let edge = new Set<string>();
  let turn = 0;
  const address = (to: number, more: string) =>
    `/api/journal?from=${from}&to=${to}&find=${encodeURIComponent(find.value.trim())}${more}`;

  const row = (entry: Entry) => {
    const alarm = texts.get(entry.subject);
    const screen = alarm && screenOf(plant, alarm.tag);
    const served = entry.change === "served" || entry.change === "taken_back";
    const place = alarm && screen !== undefined ? h("a", { href: toScreen(screen, alarm.tag) }, alarm.tag) : served ? h("a", { href: toMaintenance(entry.subject) }, entry.subject) : entry.subject;
    const until = entry.shelved_until === undefined ? "" : ` ${t("until")} ${time(entry.shelved_until)}`;
    return h(
      "tr",
      {},
      h("td", {}, h("time", { datetime: new Date(entry.time).toISOString() }, time(entry.time))),
      h("td", {}, `${t(CHANGES[entry.change])}${until}${entry.change === "applied" ? ` ${entry.value ?? ""}` : ""}`),
      h("td", {}, alarm?.text ?? ""),
      h("td", {}, place),
      h("td", {}, entry.by ?? ""),
    );
  };

  const load = async (fresh: boolean) => {
    const mine = ++turn;
    if (fresh) {
      oldest = Date.now();
      from = oldest - Number(hours.value) * HOUR;
      edge = new Set();
      csv.href = told(address(oldest, "&format=csv"));
    }
    try {
      const { entries } = await getJson<{ entries: Entry[] }>(told(address(oldest, `&most=${MOST + edge.size}`)));
      if (mine !== turn) return;
      const news = entries.filter((e) => !edge.has(JSON.stringify(e))).reverse();
      if (fresh) body.replaceChildren();
      body.append(...news.map(row));
      oldest = entries[0]?.time ?? oldest;
      edge = new Set(entries.filter((e) => e.time === oldest).map((e) => JSON.stringify(e)));
      older.hidden = entries.length < MOST;
      note.textContent = body.children.length === 0 ? t("nothingHappened") : "";
    } catch (error) {
      if (mine === turn) note.textContent = `${t("failed")} ${String(error)}`;
    }
    table.hidden = body.children.length === 0;
  };
  hours.addEventListener("change", () => void load(true));
  let typing = 0;
  find.addEventListener("input", () => {
    window.clearTimeout(typing);
    typing = window.setTimeout(() => void load(true), 250);
  });
  older.addEventListener("click", () => void load(false));

  let count = -1;
  return {
    element: h("div", { class: "page" }, tabs, h("div", { class: "who" }, hours, find, csv), note, table, older),
    alarms(alarms: Alarm[], event) {
      tabs.replaceChildren(alarmTabs("journal", alarms, plant));
      // new entries appear by themselves, unless somebody has gone back in time
      if (count !== event && body.children.length <= MOST) void load(true);
      count = event;
    },
  };
}
