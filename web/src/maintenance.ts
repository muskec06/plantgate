// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// What has to be done on the machines: what is due first, how much of each limit is used up, who did
// it last, and the place to write down that it was done. A service is no alarm and has none of its
// colours. Days are those of the plant.

import { type Plant, getJson, postJson } from "./api.js";
import { h } from "./dom.js";
import { day, moment, percent } from "./reports.js";
import { toMaintenance, toScreen } from "./route.js";
import { mayOperate, signedIn } from "./session.js";
import { remember, userName } from "./settings.js";
import { type Key, number, t, time, told } from "./text.js";
import { screenOf } from "./tree.js";

type State = "due" | "soon" | "unknown" | "ok";

interface Limit {
  amount: number;
  interval: "h" | "starts" | "closings" | "days" | "weeks" | "months" | "years";
  used: number;
  /** 1 when the limit is reached. */
  part: number;
  /** Less than all of the time: it is at least so much. */
  known: number;
  /** How often the counter began anew. */
  jumps: number;
  /** Of the calendar: when it is reached. */
  day?: string;
}

interface Service {
  id: string;
  equipment: string;
  text: string;
  state: State;
  /** Local time; since the last entry, or since the first day on record. */
  since?: string;
  entry?: number;
  by?: string;
  /** What the counter of hours shows now, where there is one. */
  counter?: number | null;
  limits: Limit[];
}

interface Entry {
  entry: number;
  service: string;
  at: string;
  by: string;
  hours?: number;
  note: string;
  /** Who has taken it back. */
  back?: string;
}

interface Answer {
  due: number;
  soon: number;
  /** The date at the plant. */
  today: string;
  services: Service[];
  entries?: Entry[];
}

const STATES: Record<State, Key> = { due: "isDue", soon: "isSoon", unknown: "isUnknown", ok: "isOk" };
const UNITS: Record<Limit["interval"], Key> = { h: "unitHour", starts: "unitStarts", closings: "unitClosings", days: "unitDays", weeks: "unitWeeks", months: "unitMonths", years: "unitYears" };
/** Less than half a percent is the beginning and the end of a scan. */
const WHOLE = 0.995;

/** How many are due, for the bar at the top. */
export async function countDue(): Promise<number> {
  return (await getJson<{ due: number }>("/api/services?count=1")).due;
}

function limit(one: Limit): HTMLElement {
  const fill = h("span");
  fill.style.width = `${Math.min(1, Math.max(0, one.part)) * 100}%`;
  const bar = h("span", { class: `use${one.part >= 1 ? " full" : ""}`, "aria-hidden": "true" }, fill);
  let text: string;
  if (one.day !== undefined) text = `${t("dueBy")} ${day(one.day)}`;
  else {
    // a limit is reached when it says so, not when it is rounded
    const used = one.known <= 0 ? "?" : `${one.known < WHOLE ? `${t("atLeast")} ` : ""}${number(Math.floor(one.used), 0)}`;
    text = `${used} / ${number(one.amount, 0)} ${t(UNITS[one.interval])}`;
  }
  const notes = [one.known > 0 && one.known < WHOLE ? `${t("notSeen")}: ${percent(1 - one.known)}` : "", one.jumps > 0 ? t("restarts") : ""];
  const note = notes.filter((x) => x !== "").join("; ");
  return h("div", { class: "limit" }, bar, h("span", {}, text), note === "" ? null : h("span", { class: "soft" }, note));
}

function state(service: Service): HTMLElement {
  return h("span", { class: `service ${service.state}` }, t(STATES[service.state]));
}

function last(service: Service): string {
  if (service.since === undefined) return t("neverDone");
  const when = day(service.since);
  return service.by === undefined ? `${t("neverDone")}; ${t("countedSince")} ${when}` : `${when}, ${service.by}`;
}

/** The services of one equipment for its faceplate; nothing where it has none. */
export async function servicesOf(equipment: string): Promise<HTMLElement | null> {
  const { services } = await getJson<Answer>(told(`/api/services?of=${encodeURIComponent(equipment)}`));
  if (services.length === 0) return null;
  const all = services.map((service) => h("div", { class: "upkeep" }, h("p", {}, state(service), " ", service.text), ...service.limits.map(limit)));
  return h("section", {}, h("h3", {}, t("maintenance")), ...all, h("a", { href: toMaintenance(equipment) }, t("details")));
}

export interface MaintenanceView {
  element: HTMLElement;
  /** The number of the last event: something may have been written down. */
  alarms(alarms: unknown, event: number): void;
  close(): void;
}

export function maintenanceView(plant: Plant, of: string | undefined): MaintenanceView {
  const names = new Map(plant.equipment.map((e) => [e.id, e.label]));
  const note = h("p", { role: "status" }, t("loading"));
  const trouble = h("p", { role: "alert", class: "trouble" });
  const body = h("div");
  const csv = h("a", { class: "button", download: "maintenance.csv", href: told(`/api/services?format=csv${of === undefined ? "" : `&of=${encodeURIComponent(of)}`}`) }, "CSV");
  const bar = h(
    "div",
    { class: "who" },
    of === undefined ? null : h("a", { class: "button", href: toMaintenance() }, t("allMachines")),
    h("button", { type: "button", click: () => window.print() }, t("print")),
    csv,
  );
  const name = of === undefined ? undefined : `${of}${names.get(of) ? ` ${names.get(of) ?? ""}` : ""}`;
  const element = h(
    "div",
    { class: "page report maintenance" },
    bar,
    h("p", { class: "paper" }, plant.label || "stationowl"),
    h("h2", {}, name === undefined ? t("maintenance") : `${t("maintenance")}: ${name}`),
    ...(plant.simulated ? [h("p", { class: "paper" }, t("simulated"))] : []),
    note,
    trouble,
    body,
    h("p", { class: "source" }, t("serviceSource")),
    h("p", { class: "paper soft" }, `${t("printed")}: ${time(Date.now())}`),
  );
  let open = true;
  /** What somebody writes at the moment. Nothing moves until it is sent or left. */
  let form: HTMLElement | undefined;
  let waiting = false;
  let turn = 0;

  /** A row below another one, in which something is asked for and then sent. */
  const ask = (row: HTMLElement, button: HTMLButtonElement, yes: Key, fields: [Key, HTMLInputElement][], send: (by: string) => Promise<void>) => {
    form?.remove();
    trouble.textContent = "";
    const by = h("input", { type: "text", maxlength: "64", autocomplete: "name", required: true, value: userName() });
    const all: [Key, HTMLInputElement][] = signedIn() === undefined ? [["yourName", by], ...fields] : fields;
    const go = h("button", { type: "submit", class: "main" }, t(yes));
    const leave = () => {
      form?.remove();
      form = undefined;
      button.focus();
      if (waiting) void load();
    };
    const inside = h("form", { class: "entering" }, ...all.map(([key, input]) => h("label", {}, `${t(key)} `, input)), go, h("button", { type: "button", click: leave }, t("leaveIt")));
    inside.addEventListener("keydown", (event) => {
      if (event.key === "Escape") leave();
    });
    inside.addEventListener("submit", (event) => {
      event.preventDefault();
      const who = signedIn() ?? by.value.trim();
      if (who === "") {
        by.value = "";
        by.reportValidity();
        return;
      }
      if (signedIn() === undefined) remember("name", who);
      go.disabled = true;
      send(who)
        .then(() => {
          trouble.textContent = "";
          form?.remove();
          form = undefined;
          return load();
        })
        .catch((error: unknown) => {
          trouble.textContent = `${t("refused")} ${error instanceof Error ? error.message : String(error)}`;
          go.disabled = false;
        });
    });
    form = h("tr", { class: "asking" }, h("td", { colspan: String(row.children.length) }, inside));
    row.after(form);
    // with a name that is known already the button is the next thing wanted
    (signedIn() === undefined && by.value === "" ? by : go).focus();
  };

  const enter = (service: Service, today: string, row: HTMLElement, button: HTMLButtonElement) => {
    const date = h("input", { type: "date", required: true, max: today, value: today });
    const hours = h("input", { type: "number", min: "0", step: "any", placeholder: service.counter == null ? "" : String(Math.round(service.counter * 10) / 10) });
    const text = h("input", { type: "text", maxlength: "300" });
    const fields: [Key, HTMLInputElement][] = [["doneOn", date], ...(service.counter === undefined ? [] : [["counterShows", hours] as [Key, HTMLInputElement]]), ["note", text]];
    ask(row, button, "writeDown", fields, (by) =>
      postJson("/api/services/done", {
        service: service.id,
        by,
        note: text.value.trim(),
        // today is now
        ...(date.value === today ? {} : { at: date.value }),
        ...(hours.value === "" ? {} : { hours: Number(hours.value) }),
      }),
    );
  };

  const place = (id: string) => {
    const screen = screenOf(plant, id);
    return screen === undefined ? h("span", {}, id) : h("a", { href: toScreen(screen, id) }, id);
  };

  const services = (answer: Answer): HTMLElement => {
    const heads: Key[] = ["state", "machine", "whatToDo", "used", "lastDone"];
    const rows = answer.services.map((service) => {
      const row = h("tr", { "data-id": service.id });
      const button = h("button", { type: "button", "aria-label": `${t("wasDone")}: ${service.text}, ${service.equipment}` }, t("wasDone"));
      button.addEventListener("click", () => enter(service, answer.today, row, button));
      const label = names.get(service.equipment) ?? "";
      row.append(
        h("td", {}, state(service)),
        h("td", {}, place(service.equipment), label === "" ? null : h("div", { class: "soft" }, label)),
        h("td", {}, service.text),
        h("td", { class: "limits" }, ...service.limits.map(limit)),
        h("td", {}, of === undefined ? h("a", { href: toMaintenance(service.equipment), title: t("entries") }, last(service)) : last(service)),
        h("td", { class: "actions" }, mayOperate() ? button : null),
      );
      return row;
    });
    const head = h("tr", {}, ...heads.map((key) => h("th", { scope: "col" }, t(key))), h("th", { class: "actions" }));
    return h("div", { class: "scroll" }, h("table", { class: "alarms" }, h("thead", {}, head), h("tbody", {}, ...rows)));
  };

  const entries = (answer: Answer): HTMLElement => {
    const all = answer.entries ?? [];
    const texts = new Map(answer.services.map((service) => [service.id, service.text]));
    const heads: Key[] = ["doneOn", "whatToDo", "by", "counterShows", "note"];
    const rows = all.map((entry) => {
      const row = h("tr", { class: entry.back === undefined ? "" : "back", "data-entry": String(entry.entry) });
      const text = texts.get(entry.service) ?? entry.service;
      const button = h("button", { type: "button", "aria-label": `${t("takeBack")}: ${text}, ${moment(entry.at)}` }, t("takeBack"));
      button.addEventListener("click", () => {
        const why = h("input", { type: "text", maxlength: "300" });
        ask(row, button, "takeBack", [["reason", why]], (by) => postJson("/api/services/take-back", { entry: entry.entry, by, note: why.value.trim() }));
      });
      row.append(
        h("td", {}, moment(entry.at)),
        h("td", {}, text),
        h("td", {}, entry.by),
        h("td", {}, entry.hours === undefined ? "" : `${number(entry.hours, Number.isInteger(entry.hours) ? 0 : 1)} ${t("unitHour")}`),
        h("td", {}, entry.note),
        entry.back === undefined ? h("td", { class: "actions" }, mayOperate() ? button : null) : h("td", {}, `${t("takenBackBy")} ${entry.back}`),
      );
      return row;
    });
    const head = h("tr", {}, ...heads.map((key) => h("th", { scope: "col" }, t(key))), h("th"));
    const table = h("div", { class: "scroll" }, h("table", { class: "alarms entries" }, h("thead", {}, head), h("tbody", {}, ...rows)));
    return h("section", {}, h("h3", {}, t("entries")), all.length === 0 ? h("p", {}, t("noEntries")) : table);
  };

  const load = async () => {
    if (form !== undefined) {
      waiting = true;
      return;
    }
    waiting = false;
    const mine = ++turn;
    try {
      const answer = await getJson<Answer>(told(`/api/services${of === undefined ? "" : `?of=${encodeURIComponent(of)}`}`));
      if (!open || mine !== turn) return;
      if (form !== undefined) {
        waiting = true;
        return;
      }
      note.textContent = answer.services.length === 0 ? t("noServices") : "";
      if (answer.services.length === 0) body.replaceChildren();
      else body.replaceChildren(services(answer), ...(of === undefined ? [] : [entries(answer)]));
    } catch (error) {
      if (open && mine === turn) note.textContent = `${t("failed")} ${String(error)}`;
    }
  };

  let seen = -1;
  return {
    element,
    alarms(_, event) {
      // asked for at the start and when something has happened
      if (event !== seen) void load();
      seen = event;
    },
    close() {
      open = false;
    },
  };
}
