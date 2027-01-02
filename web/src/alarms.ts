// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The alarm list: what needs attention first, and what can be done about it.

import { type Alarm, PRIORITIES, type Plant, postJson } from "./api.js";
import { h } from "./dom.js";
import { mark } from "./mark.js";
import { toPast, toScreen } from "./route.js";
import { mayOperate, signedIn } from "./session.js";
import { remember, userName } from "./settings.js";
import { t, time } from "./text.js";
import { screenOf } from "./tree.js";

/** Minutes an alarm can be shelved for. */
const SHELVES: [number, string][] = [[15, "15 min"], [60, "1 h"], [240, "4 h"], [480, "8 h"], [1440, "24 h"]];

export interface AlarmView {
  element: HTMLElement;
  /** The alarms now, and the number of the last event. */
  alarms(alarms: Alarm[], event: number): void;
}

const isOpen = (a: Alarm) => a.state === "active" || a.state === "returned";

/** Not acknowledged first, then by priority, then the newest. */
export function byNeed(a: Alarm, b: Alarm): number {
  return (
    Number(isOpen(b)) - Number(isOpen(a)) ||
    PRIORITIES.indexOf(a.priority) - PRIORITIES.indexOf(b.priority) ||
    b.since - a.since ||
    (a.id < b.id ? -1 : 1)
  );
}

/** When something happened, as the way to the screen at that moment where values are kept. */
export function whenSeen(plant: Plant, at: number, tag: string | undefined): HTMLElement {
  const text = h("time", { datetime: new Date(at).toISOString() }, time(at));
  const screen = screenOf(plant, tag ?? "");
  if (!plant.history || at <= 0 || screen === undefined) return text;
  return h("a", { href: toPast(screen, { at, mark: tag }), class: "when", title: t("showThen") }, text);
}

export function alarmTabs(here: "alarms" | "shelved" | "journal" | "commands", alarms: Alarm[], plant: Plant): HTMLElement {
  const shelved = alarms.filter((a) => a.shelved_until !== undefined).length;
  const tab = (view: typeof here, address: string, label: string) => {
    const at: Record<string, string> = view === here ? { "aria-current": "page" } : {};
    return h("a", { href: address, ...at }, label);
  };
  return h(
    "nav",
    { class: "tabs", "aria-label": t("alarms") },
    tab("alarms", "#/alarms", `${t("alarms")} (${alarms.length - shelved})`),
    tab("shelved", "#/alarms/shelved", `${t("shelved")} (${shelved})`),
    tab("journal", "#/journal", t("journal")),
    plant.commands.length > 0 ? tab("commands", "#/commands", t("commands")) : null,
  );
}

export function alarmView(plant: Plant, shelved: boolean): AlarmView {
  const tabs = h("div");
  const trouble = h("p", { role: "alert", class: "trouble" });
  const name = h("input", { type: "text", maxlength: "64", autocomplete: "name", value: userName() });
  name.addEventListener("change", () => remember("name", name.value.trim()));
  const body = h("tbody");
  const empty = h("p", {}, t(shelved ? "nothingShelved" : "nothing"));
  const heads = [t("priority"), t("state"), t("since"), t("alarm"), t("place"), ""];
  const table = h("table", { class: "alarms" }, h("thead", {}, h("tr", {}, ...heads.map((x) => h("th", { scope: "col" }, x)))), body);

  const act = async (what: string, alarm: Alarm, more: Record<string, number> = {}) => {
    trouble.textContent = "";
    const by = signedIn() ?? name.value.trim();
    if (by === "") {
      trouble.textContent = t("whoFirst");
      name.focus();
      return;
    }
    if (signedIn() === undefined) remember("name", by);
    try {
      // the new state comes over the stream, to everybody
      await postJson(`/api/alarms/${what}`, { alarm: alarm.id, by, ...more });
    } catch (error) {
      trouble.textContent = `${t("refused")} ${String(error)}`;
    }
  };

  const row = (alarm: Alarm) => {
    const actions = h("td", { class: "actions" });
    const button = (label: string, click: () => void) =>
      h("button", { type: "button", click, "aria-label": `${label}: ${alarm.text}` }, label);
    // a role that only looks gets no buttons
    if (!mayOperate()) actions.replaceChildren();
    else if (isOpen(alarm)) actions.append(button(t("acknowledge"), () => void act("acknowledge", alarm)));
    if (mayOperate() && alarm.shelved_until !== undefined) {
      actions.append(button(t("unshelve"), () => void act("unshelve", alarm)));
    } else if (mayOperate() && alarm.state !== "normal") {
      const options = SHELVES.map(([minutes, label]) => h("option", { value: String(minutes) }, label));
      const pick = h("select", { "aria-label": `${t("shelve")}: ${alarm.text}` }, h("option", { value: "" }, `${t("shelve")}…`), ...options);
      pick.addEventListener("change", () => {
        const minutes = Number(pick.value);
        pick.value = "";
        if (minutes > 0) void act("shelve", alarm, { minutes });
      });
      actions.append(pick);
    }
    const screen = screenOf(plant, alarm.tag);
    const place = screen === undefined ? alarm.tag : h("a", { href: toScreen(screen, alarm.tag) }, alarm.tag);
    const until = alarm.shelved_until === undefined ? "" : `, ${t("shelvedUntil")} ${time(alarm.shelved_until)}`;
    const known = alarm.known ? "" : `, ${t("unknown")}`;
    return h(
      "tr",
      { class: `${alarm.priority}${isOpen(alarm) ? " open" : ""}`, "data-id": alarm.id },
      h("td", { class: `some ${alarm.priority}` }, mark(alarm.priority, alarm.state === "active" || alarm.state === "acknowledged"), t(alarm.priority)),
      h("td", {}, `${t(alarm.state)}${until}${known}`),
      h("td", {}, whenSeen(plant, alarm.since, alarm.tag)),
      h("td", {}, alarm.text),
      h("td", {}, place),
      actions,
    );
  };

  let latest: Alarm[] = [];
  let rows = new Map<string, { text: string; row: HTMLElement }>();
  const show = () => {
    tabs.replaceChildren(alarmTabs(shelved ? "shelved" : "alarms", latest, plant));
    const wanted = latest.filter((a) => (a.shelved_until !== undefined) === shelved).sort(byNeed);
    // somebody is about to click: rows stay where they are, new ones go to the end
    const busy = body.matches(":hover") || body.contains(document.activeElement);
    const now = new Map(wanted.map((a) => [a.id, a]));
    const order = busy ? [...rows.keys(), ...wanted.map((a) => a.id).filter((id) => !rows.has(id))] : [...now.keys()];
    const next: typeof rows = new Map();
    for (const id of order) {
      const alarm = now.get(id);
      const old = rows.get(id);
      const text = JSON.stringify(alarm);
      if (old && (!alarm || old.text === text)) {
        // it is over, but its place is kept until the pointer has left
        if (!alarm) {
          old.row.classList.add("gone");
          for (const control of old.row.querySelectorAll<HTMLButtonElement | HTMLSelectElement>("button,select")) control.disabled = true;
        }
        next.set(id, alarm ? old : { text: "", row: old.row });
      } else if (alarm) {
        next.set(id, { text, row: row(alarm) });
      }
    }
    rows = next;
    const elements = [...rows.values()].map((r) => r.row);
    // untouched when nothing has moved, so that a menu stays open
    if (elements.length !== body.children.length || elements.some((e, i) => e !== body.children[i])) body.replaceChildren(...elements);
    empty.hidden = elements.length > 0;
    table.hidden = elements.length === 0;
  };
  body.addEventListener("pointerleave", () => show());
  body.addEventListener("focusout", (event) => {
    if (!body.contains(event.relatedTarget as Node | null)) window.setTimeout(show);
  });

  return {
    element: h("div", { class: "page" }, tabs, signedIn() === undefined ? h("label", { class: "who" }, `${t("yourName")} `, name) : null, trouble, empty, table),
    alarms(alarms) {
      latest = alarms;
      show();
    },
  };
}
