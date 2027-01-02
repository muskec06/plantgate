// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// A report of the plant for a day or a month that is over, for the screen and for paper. First
// what stands out, then the tables. Times are those of the plant.

import { getJson, type Plant, type Priority, PRIORITIES } from "./api.js";
import { type Child, h } from "./dom.js";
import { mark } from "./mark.js";
import { type ReportAt, toEnergy, toReport } from "./route.js";
import { type Key, number, t, telling, time, told } from "./text.js";

interface Listed {
  name: string;
  label: string;
  each: "day" | "month";
  /** Empty as long as no day is closed. */
  first: string;
}

interface Report {
  name: string;
  label: string;
  each: "day" | "month";
  at: string;
  before?: string;
  after?: string;
  /** Local time, `2027-01-02T00:00`. */
  from: string;
  to: string;
  clock: string;
  whole: boolean;
  known: number;
  notable: { what: "unseen" | "often" | "long" | "open" | "away" | "due"; id?: string; part?: number; times?: number; time?: number }[];
  energy: { depth: number; label: string; after: string; id?: string; origin: "counter" | "power" | "rest"; taken: number; given: number; reactive: number | null; known: number; unsure: number }[];
  alarms: { id: string; text: string; priority: Priority | ""; raised: number; on: number; acknowledged: number; waited: number; open: boolean }[];
  machines: { id: string; label: string; ran: number; starts: number; known: number }[];
  devices: { place: string; lost: number; away: number; open: boolean }[];
  values: { id: string; label: string; unit: string; digits: number; lowest?: number; lowest_at?: string; highest?: number; highest_at?: string; mean: number | null; known: number }[];
  /** Became due, or with a time was done. */
  services?: { id: string; text: string; open?: boolean; at?: string; by?: string; note?: string }[];
}

/** Less than half a percent is the beginning and the end of a scan. */
const WHOLE = 0.995;

/** A date of the plant, without the clock of this computer. */
function date(text: string, options: Intl.DateTimeFormatOptions): string {
  return new Date(`${text}Z`).toLocaleString(telling(), { timeZone: "UTC", ...options });
}

export const moment = (text: string) => date(text, { dateStyle: "medium", timeStyle: "short", hourCycle: "h23" });
export const day = (text: string) => date(text.length > 10 ? text : `${text}T00:00`, { dateStyle: "medium" });
const clock = (text: string) => date(text, { hour: "2-digit", minute: "2-digit", hourCycle: "h23" });

/** 3 h 05 min */
function length(ms: number): string {
  const minutes = Math.round(ms / 60_000);
  if (minutes === 0) return `${Math.round(ms / 1000)} ${t("unitSecond")}`;
  const rest = minutes % 60;
  if (minutes < 60) return `${minutes} ${t("unitMinute")}`;
  return `${Math.floor(minutes / 60)} ${t("unitHour")} ${String(rest).padStart(2, "0")} ${t("unitMinute")}`;
}

/** Never 0 % or 100 % of what is between them. */
export function percent(part: number): string {
  return (part === 1 ? 1 : Math.min(0.99, Math.max(0.01, part))).toLocaleString(telling(), { style: "percent" });
}

const unseen = (known: number) => (known < WHOLE ? `${t("notSeen")}: ${percent(1 - known)}` : "");
const amount = (...children: Child[]) => h("td", { class: "amount" }, ...children);

/** A table with its name; nothing without rows. A column without anything in it is left out. */
function table(name: Key, heads: [string, ("amount" | "")?][], rows: HTMLTableCellElement[][]): HTMLElement | null {
  if (rows.length === 0) return null;
  const used = heads.map((_, i) => rows.some((row) => (row[i]?.childNodes.length ?? 0) > 0));
  const head = heads.filter((_, i) => used[i]).map(([text, kind]) => h("th", { scope: "col", class: kind ?? "" }, text));
  const body = rows.map((row) => h("tr", {}, ...row.filter((_, i) => used[i])));
  const all = h("table", { class: "alarms amounts" }, h("thead", {}, h("tr", {}, ...head)), h("tbody", {}, ...body));
  return h("section", {}, h("h3", {}, t(name)), h("div", { class: "scroll" }, all));
}

/** A cell that is empty without a text. */
const cell = (text: string) => (text === "" ? h("td") : h("td", {}, text));

function share(part: number): HTMLTableCellElement {
  const bar = h("span", { class: "share" });
  bar.style.width = `${Math.min(1, Math.max(0, part)) * 100}%`;
  return h("td", { class: "shares", "aria-hidden": "true" }, bar);
}

function notable(report: Report): HTMLElement {
  const texts = new Map(report.alarms.map((alarm) => [alarm.id, alarm.text]));
  const say = ({ what, id = "", part = 0, times = 0, time = 0 }: Report["notable"][number]): [Key, string] => {
    const alarm = `${texts.get(id) || id} (${id})`;
    if (what === "unseen") return ["standsUnseen", percent(part)];
    if (what === "away") return ["standsAway", `${id}, ${length(time)}`];
    if (what === "due") return ["standsDue", String(times)];
    if (what === "open") return ["standsOpen", String(times)];
    if (what === "often") return ["standsOften", `${alarm}, ${times} ×`];
    return ["standsLong", `${alarm}, ${length(time)}`];
  };
  const rows = report.notable.map(say).map(([key, text]) => h("div", {}, h("dt", {}, t(key)), h("dd", {}, text)));
  return rows.length === 0 ? h("p", { class: "calm" }, t("standsNothing")) : h("dl", { class: "stands" }, ...rows);
}

function tables(report: Report): (HTMLElement | null)[] {
  const { energy, alarms, machines, devices, values, services = [] } = report;
  const at = (text?: string) => (text === undefined ? h("td") : h("td", { class: "soft" }, report.each === "day" ? clock(text) : moment(text)));
  const most = Math.max(...energy.map((line) => line.taken), 1e-9);
  const period = Date.parse(`${report.to}Z`) - Date.parse(`${report.from}Z`);
  const some = (value: number | null) => (value === null ? amount() : amount(number(value, 1)));
  return [
    table(
      "energy",
      [[t("place")], [t("name")], [t("kwh"), "amount"], [""], [t("given"), "amount"], [t("kvarh"), "amount"], [t("details")]],
      energy.map((line) => {
        const name = line.id === undefined ? h("span", {}, t("notMeasured")) : h("a", { href: toEnergy({ span: report.each, at: report.at, of: line.id }) }, line.id);
        name.style.marginInlineStart = `${line.depth * 1.1}rem`;
        const notes = [line.origin === "power" ? t("fromPower") : "", unseen(line.known), line.unsure > 0 ? `${t("unsure")}: ${number(line.unsure, 1)} ${t("kwh")}` : ""];
        return [h("td", {}, name), cell(line.label), amount(number(line.taken, 1)), share(line.taken / most), line.given === 0 ? amount() : some(line.given), some(line.reactive), cell(notes.filter((x) => x !== "").join("; "))];
      }),
    ),
    table(
      "alarms",
      [[t("alarm")], [t("text")], [t("times"), "amount"], [t("onFor"), "amount"], [t("waited"), "amount"], [t("details")]],
      alarms.map((alarm) => {
        const known = PRIORITIES.find((priority) => priority === alarm.priority);
        const sign = known === undefined ? null : h("span", { class: `count some ${known}`, title: t(known) }, mark(known, true), " ");
        return [
          h("td", {}, sign, alarm.id),
          cell(alarm.text),
          amount(String(alarm.raised)),
          amount(length(alarm.on)),
          alarm.acknowledged === 0 ? amount() : amount(length(alarm.waited / alarm.acknowledged)),
          cell(alarm.open ? t("openAtEnd") : ""),
        ];
      }),
    ),
    table(
      "machines",
      [[t("place")], [t("name")], [t("ran"), "amount"], [""], [t("starts"), "amount"], [t("details")]],
      machines.map((machine) => [cell(machine.id), cell(machine.label), amount(length(machine.ran)), share(machine.ran / period), amount(String(machine.starts)), cell(unseen(machine.known))]),
    ),
    table(
      "outages",
      [[t("device")], [t("times"), "amount"], [t("awayFor"), "amount"], [t("details")]],
      devices.map((device) => [cell(device.place), amount(String(device.lost)), amount(length(device.away)), cell(device.open ? t("awayAtEnd") : "")]),
    ),
    table(
      "values",
      [[t("place")], [t("name")], [t("lowest"), "amount"], [""], [t("mean"), "amount"], [t("highest"), "amount"], [""], [t("unit")], [t("details")]],
      values.map((value) => {
        const shown = (x?: number | null) => (x === undefined || x === null ? amount() : amount(number(x, value.digits)));
        return [cell(value.id), cell(value.label), shown(value.lowest), at(value.lowest_at), shown(value.mean), shown(value.highest), at(value.highest_at), cell(value.unit), cell(unseen(value.known))];
      }),
    ),
    table(
      "maintenance",
      [[t("service")], [t("whatToDo")], [t("change")], [t("time")], [t("by")], [t("note")]],
      services.map((one) => [
        cell(one.id),
        cell(one.text),
        cell(one.at !== undefined ? t("servedThen") : one.open === true ? `${t("becameDue")}, ${t("dueAtEnd")}` : t("becameDue")),
        at(one.at),
        cell(one.by ?? ""),
        cell(one.note ?? ""),
      ]),
    ),
  ];
}

export function reportView(plant: Plant, asked: ReportAt): { element: HTMLElement; close(): void } {
  const note = h("p", { role: "status" }, t("loading"));
  const bar = h("div", { class: "who" });
  const paper = h("article", { class: "report", hidden: true });
  const element = h("div", { class: "page" }, bar, note, paper);
  let open = true;

  const show = (list: Listed[], report: Report) => {
    const go = (at: string | undefined) => () => {
      if (at !== undefined) location.hash = toReport({ name: report.name, at });
    };
    const step = (key: Key, sign: string, at?: string) => h("button", { type: "button", "aria-label": t(key), title: t(key), disabled: at === undefined, click: go(at) }, sign);
    const links = list.map((one) => h("a", { class: "button", href: toReport({ name: one.name }), ...(one.name === report.name ? { "aria-current": "page" } : {}) }, one.label || one.name));
    const csv = told(`/api/reports?name=${encodeURIComponent(report.name)}&at=${report.at}&format=csv`);
    bar.replaceChildren(
      ...links,
      step("earlier", "‹", report.before),
      step("later", "›", report.after),
      h("button", { type: "button", click: () => window.print() }, t("print")),
      h("a", { class: "button", download: `${report.name}-${report.at}.csv`, href: csv }, "CSV"),
    );
    const day = `${report.at}T00:00`;
    const title = report.each === "month" ? date(day, { month: "long", year: "numeric" }) : date(day, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
    const facts = [`${moment(report.from)} – ${moment(report.to)} (${report.clock})`, ...(report.whole ? [] : [t("notOver")])];
    paper.replaceChildren(
      h("p", { class: "paper" }, plant.label || "stationowl"),
      h("h2", {}, `${report.label || report.name}: ${title}`),
      h("p", { class: "soft" }, facts.join(". ")),
      ...(plant.simulated ? [h("p", { class: "paper" }, t("simulated"))] : []),
      h("h3", {}, t("stands")),
      notable(report),
      ...tables(report).filter((x) => x !== null),
      h("p", { class: "source" }, t("reportSource")),
      h("p", { class: "paper soft" }, `${t("printed")}: ${time(Date.now())}`),
    );
    document.title = `${report.label || report.name} ${report.each === "month" ? report.at.slice(0, 7) : report.at}${plant.label ? ` – ${plant.label}` : ""}`;
    paper.hidden = false;
    note.textContent = "";
  };

  const load = async () => {
    try {
      const { reports } = await getJson<{ reports: Listed[] }>(told("/api/reports"));
      const first = reports[0];
      const name = asked.name ?? first?.name;
      if (first === undefined || name === undefined) {
        note.textContent = t("noReports");
      } else if (first.first === "") {
        note.textContent = t("noDay");
      } else {
        const at = asked.at === undefined ? "" : `&at=${asked.at}`;
        const report = await getJson<Report>(told(`/api/reports?name=${encodeURIComponent(name)}${at}`));
        if (open) show(reports, report);
      }
    } catch (error) {
      note.textContent = `${t("failed")} ${String(error)}`;
    }
  };
  void load();
  return {
    element,
    close() {
      open = false;
    },
  };
}
