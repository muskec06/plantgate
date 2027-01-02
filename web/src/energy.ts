// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// Who took how much energy in a day, a week, a month or a year: bars of one meter, and a table of
// all with what hangs on what. Times are those of the plant.

import { getJson } from "./api.js";
import { type Bar, Bars } from "./bars.js";
import { h } from "./dom.js";
import { type EnergyAt, type Span, toEnergy } from "./route.js";
import { type Key, number, t, telling, told } from "./text.js";

interface Sum {
  taken: number;
  given: number;
  reactive: number | null;
  /** The part of the time in which it was known. */
  known: number;
  /** kWh of which nobody knows when. */
  unsure: number;
  restarts: number;
}

interface Line {
  depth: number;
  label: string;
  after: string;
  /** None for what no meter measured. */
  id?: string;
  origin: "counter" | "power" | "rest";
}

interface Answer {
  clock: string;
  at: string;
  before: string;
  /** None while it is not over. */
  after?: string;
  shifts: boolean;
  tariffs: boolean;
  /** What `groups` are divided by, in the order of the plant. */
  periods: { id: string; label: string }[];
  lines: Line[];
  groups: { time: string; period: string; length: number; sums: Sum[] }[];
}

/** What a span is divided into. */
const EACH = { day: "hour", week: "day", month: "day", year: "month" } as const;
const SPANS: [Span, Key][] = [["day", "aDay"], ["week", "aWeek"], ["month", "aMonth"], ["year", "aYear"]];
/** Less than half a percent is the beginning and the end of a scan. */
const WHOLE = 0.995;
const MINUTE = 60_000;
const DAY = 86_400_000;
const NOTHING: Sum = { taken: 0, given: 0, reactive: null, known: 0, unsure: 0, restarts: 0 };

/** A date of the plant, without the clock of this computer. */
function day(text: string, options: Intl.DateTimeFormatOptions): string {
  const full = text.length === 7 ? `${text}-01` : text.slice(0, 10);
  return new Date(`${full}T00:00:00Z`).toLocaleDateString(telling(), { timeZone: "UTC", ...options });
}

function title(span: Span, at: string): string {
  if (span === "year") return at.slice(0, 4);
  if (span === "month") return day(at, { month: "long", year: "numeric" });
  const one = (text: string) => day(text, { weekday: "short", day: "numeric", month: "long", year: "numeric" });
  if (span === "day") return one(at);
  return `${one(at)} – ${one(new Date(Date.parse(at) + 6 * DAY).toISOString())}`;
}

/** The times that a span is divided into, also those without an amount. */
function slotsOf(span: Span, at: string): string[] {
  const two = (n: number) => String(n).padStart(2, "0");
  if (span === "day") return Array.from({ length: 24 }, (_, i) => `${at}T${two(i)}:00`);
  if (span === "year") return Array.from({ length: 12 }, (_, i) => `${at.slice(0, 4)}-${two(i + 1)}`);
  const days = span === "week" ? 7 : new Date(Date.UTC(Number(at.slice(0, 4)), Number(at.slice(5, 7)), 0)).getUTCDate();
  return Array.from({ length: days }, (_, i) => new Date(Date.parse(at) + i * DAY).toISOString().slice(0, 10));
}

/** Sums of one line put together; `lengths` are those of their times. */
function add(sums: Sum[], lengths: number[]): Sum {
  const time = lengths.reduce((a, b) => a + b, 0);
  const all = (of: (sum: Sum) => number) => sums.reduce((a, sum) => a + of(sum), 0);
  return {
    taken: all((x) => x.taken),
    given: all((x) => x.given),
    reactive: sums.some((x) => x.reactive !== null) ? all((x) => x.reactive ?? 0) : null,
    known: time === 0 ? 0 : sums.reduce((a, sum, i) => a + sum.known * (lengths[i] ?? 0), 0) / time,
    unsure: all((x) => x.unsure),
    restarts: all((x) => x.restarts),
  };
}

function notes(sum: Sum): string[] {
  const out = [];
  if (sum.known < WHOLE) out.push(`${t("notSeen")}: ${(1 - sum.known).toLocaleString(telling(), { style: "percent" })}`);
  if (sum.unsure > 0) out.push(`${t("unsure")}: ${number(sum.unsure, 1)} ${t("kwh")}`);
  if (sum.restarts > 0) out.push(`${t("restarts")}: ${sum.restarts}`);
  return out;
}

const keyOf = (line: Line) => line.id ?? `after ${line.after}`;

export function energyView(at: EnergyAt): { element: HTMLElement; close(): void } {
  const go = (more: Partial<EnergyAt>) => {
    location.hash = toEnergy({ ...at, ...more });
  };
  const pick = (label: string, now: string, options: [string, string][], chosen: (value: string) => void) => {
    const change = (event: Event) => chosen((event.target as HTMLSelectElement).value);
    return h("select", { "aria-label": label, change }, ...options.map(([value, text]) => h("option", { value, selected: value === now }, text)));
  };
  const span = pick(t("window"), at.span, SPANS.map(([value, key]) => [value, t(key)]), (value) => go({ span: value as Span }));
  const earlier = h("button", { type: "button", "aria-label": t("earlier"), title: t("earlier"), disabled: true }, "‹");
  const later = h("button", { type: "button", "aria-label": t("later"), title: t("later"), disabled: true }, "›");
  const split = h("span");
  const by = `${EACH[at.span]}${at.split === undefined ? "" : `,${at.split}`}`;
  const address = `/api/energy?span=${at.span}${at.at === undefined ? "" : `&at=${at.at}`}&by=${by}`;
  const csv = h("a", { class: "button", download: "energy.csv", href: told(`${address}&format=csv`) }, "CSV");
  const heading = h("h2");
  const note = h("p", { role: "status" }, t("loading"));
  const legend = h("p", { class: "keys" });
  const bars = new Bars();
  const table = h("table", { class: "alarms amounts" });
  const what = h("h3");
  const shown = h("div", { hidden: true }, what, bars.element, legend, h("div", { class: "scroll" }, table));

  let answer: Answer | undefined;
  const draw = () => {
    if (!answer) return;
    const { lines, groups } = answer;
    const found = at.of === undefined ? 0 : lines.findIndex((line) => keyOf(line) === at.of);
    const chosen = Math.max(0, found);
    const line = lines[chosen];
    shown.hidden = groups.length === 0 || line === undefined;
    note.textContent = shown.hidden ? t("nothingCounted") : found < 0 ? `${t("noMeter")} ${at.of ?? ""}` : "";
    if (!line || shown.hidden) return;
    const divided = at.split !== undefined;
    const all = answer.periods.map((p, i) => ({ id: p.id, text: p.label || p.id, colour: Math.min(i + 1, 8) }));
    const outside = groups.some((g) => g.period === "") ? [{ id: "", text: divided ? t("outside") : "", colour: divided ? 0 : 1 }] : [];
    const periods = [...all, ...outside];
    what.textContent = line.id === undefined ? `${t("notMeasured")}: ${line.after}` : `${line.id} ${line.label}`;

    const slots = slotsOf(at.span, answer.at);
    const places = slots.map((slot): Bar => {
      // an hour that comes twice stands in one place
      const here = groups.filter((g) => g.time.slice(0, slot.length) === slot);
      const one = (of: typeof here) => add(of.map((g) => g.sums[chosen] ?? NOTHING), of.map((g) => g.length));
      const sum = one(here);
      const short = at.span === "day" ? slot.slice(11, 13) : at.span === "year" ? day(slot, { month: "short" }) : at.span === "week" ? day(slot, { weekday: "short", day: "numeric" }) : String(Number(slot.slice(8)));
      const long = at.span === "day" ? slot.slice(11) : at.span === "year" ? day(slot, { month: "long" }) : day(slot, { weekday: "long", day: "numeric", month: "long" });
      return {
        short,
        long,
        values: periods.map(({ id }) => one(here.filter((g) => g.period === id)).taken),
        notes: here.length === 0 ? [t("nothingCounted")] : notes(sum),
        partly: here.length > 0 && (sum.known < WHOLE || sum.unsure > 0),
      };
    });
    bars.draw(`${what.textContent}, ${t("kwh")}`, periods, places, Math.max(260, shown.clientWidth));
    legend.replaceChildren(
      ...(divided ? periods.map(({ text, colour }) => h("span", {}, h("span", { class: `box s${colour}` }), text)) : []),
      ...(places.some((bar) => bar.partly) ? [h("span", {}, h("span", { class: "box hatched" }), t("partly"))] : []),
    );

    const rows = lines.map((_, i) => ({
      sum: add(groups.map((g) => g.sums[i] ?? NOTHING), groups.map((g) => g.length)),
      parts: periods.map(({ id }) => groups.reduce((a, g) => a + (g.period === id ? (g.sums[i]?.taken ?? 0) : 0), 0)),
    }));
    const given = rows.some((row) => row.sum.given > 0);
    const reactive = rows.some((row) => row.sum.reactive !== null);
    const most = Math.max(...rows.map((row) => Math.abs(row.sum.taken)), 1e-9);
    const amount = (value: number | null) => h("td", { class: "amount" }, value === null ? "" : number(value, 1));
    const head = (text: string, kind = "") => h("th", { scope: "col", class: kind }, text);
    const body = lines.map((line, i) => {
      const { sum, parts } = rows[i] ?? { sum: NOTHING, parts: [] };
      const link = h("a", { href: toEnergy({ ...at, of: keyOf(line) }), ...(i === chosen ? { "aria-current": "true" } : {}) }, line.id ?? t("notMeasured"));
      link.style.marginInlineStart = `${line.depth * 1.1}rem`;
      const share = h("span", { class: "share" });
      share.style.width = `${(Math.max(0, sum.taken) / most) * 100}%`;
      const told = [...(line.origin === "power" ? [t("fromPower")] : []), ...notes(sum)];
      return h(
        "tr",
        { class: i === chosen ? "chosen" : "" },
        h("td", {}, link),
        h("td", {}, line.label),
        amount(sum.taken),
        h("td", { class: "shares", "aria-hidden": "true" }, share),
        ...(divided ? parts.map(amount) : []),
        given ? amount(sum.given) : null,
        reactive ? amount(sum.reactive) : null,
        h("td", {}, told.join("; ")),
      );
    });
    const heads = [
      head(t("place")),
      head(t("name")),
      head(t("kwh"), "amount"),
      h("td"),
      ...(divided ? periods.map(({ text }) => head(text, "amount")) : []),
      given ? head(t("given"), "amount") : null,
      reactive ? head(t("kvarh"), "amount") : null,
      head(t("details")),
    ];
    table.replaceChildren(h("thead", {}, h("tr", {}, ...heads)), h("tbody", {}, ...body));
  };

  let open = true;
  let timer = 0;
  const load = async () => {
    try {
      answer = await getJson<Answer>(told(address));
      if (!open) return;
      const { before, after } = answer;
      heading.textContent = `${title(at.span, answer.at)} (${answer.clock})`;
      earlier.disabled = false;
      earlier.onclick = () => go({ at: before });
      later.disabled = after === undefined;
      later.onclick = () => go({ at: after });
      const kinds: [string, string][] = [["", t("undivided")]];
      if (answer.shifts) kinds.push(["shift", t("byShift")]);
      if (answer.tariffs) kinds.push(["tariff", t("byTariff")]);
      if (kinds.length > 1 && split.children.length === 0) {
        split.append(pick(t("divide"), at.split ?? "", kinds, (value) => go({ split: value === "shift" || value === "tariff" ? value : undefined })));
      }
      draw();
      // what is over does not change
      if (after === undefined) timer = window.setTimeout(() => void load(), answer.groups.length === 0 ? MINUTE / 12 : MINUTE);
    } catch (error) {
      if (!open) return;
      note.textContent = `${t("failed")} ${String(error)}`;
      timer = window.setTimeout(() => void load(), MINUTE / 6);
    }
  };
  const watch = new ResizeObserver(draw);
  const element = h(
    "div",
    { class: "page" },
    h("div", { class: "who" }, span, earlier, later, split, csv),
    heading,
    note,
    shown,
    h("p", { class: "source" }, t("noBilling")),
  );
  watch.observe(element);
  void load();
  return {
    element,
    close() {
      open = false;
      window.clearTimeout(timer);
      watch.disconnect();
    },
  };
}
