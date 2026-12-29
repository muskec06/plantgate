// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// What was commanded, by whom and what came of it, newest first. The commander writes it.

import { type Alarm, type Plant, getJson } from "./api.js";
import { alarmTabs } from "./alarms.js";
import { ORDERS } from "./command.js";
import { h } from "./dom.js";
import { type Key, t, time } from "./text.js";

interface Entry {
  time: string;
  by: string;
  command: string;
  what: string;
  text: string;
}

const STEPS: Record<string, Key> = {
  started: "stepStarted",
  allowed: "stepAllowed",
  denied: "stepDenied",
  selected: "stepSelected",
  confirmed: "stepConfirmed",
  dropped: "commandDropped",
  late: "commandLate",
  held: "stepHeld",
  refused: "stepRefused",
  done: "stepDone",
  same: "stepSame",
  failed: "stepFailed",
  unseen: "stepUnseen",
};

export function commandLog(plant: Plant) {
  const tabs = h("div");
  const faults = h("p", { role: "alert", class: "trouble" });
  const note = h("p", { role: "status" });
  const body = h("tbody");
  const heads = [t("time"), t("commands"), t("change"), t("by"), t("details")];
  const table = h("table", { class: "alarms" }, h("thead", {}, h("tr", {}, ...heads.map((x) => h("th", { scope: "col" }, x)))), body);

  let last = "";
  const load = async () => {
    const answer = await getJson<{ faults: string[]; entries: Entry[] }>("/api/commands?most=200");
    const now = JSON.stringify(answer);
    if (now === last) return;
    last = now;
    faults.textContent = answer.faults.join("; ");
    note.textContent = answer.entries.length === 0 ? t("nothingHappened") : "";
    table.hidden = answer.entries.length === 0;
    body.replaceChildren(
      ...answer.entries.reverse().map((entry) => {
        const [equipment = "", order = ""] = entry.command.split(" ");
        const known = ORDERS[order];
        const step = STEPS[entry.what];
        return h(
          "tr",
          {},
          h("td", {}, h("time", { datetime: entry.time }, time(Date.parse(entry.time)))),
          h("td", {}, known ? `${equipment} ${t(known)}` : entry.command),
          h("td", {}, step ? t(step) : entry.what),
          h("td", {}, entry.by),
          h("td", { class: "source" }, entry.text),
        );
      }),
    );
  };
  let open = true;
  void (async () => {
    while (open) {
      try {
        await load();
      } catch (error) {
        note.textContent = `${t("failed")} ${String(error)}`;
      }
      await new Promise((done) => window.setTimeout(done, 3000));
    }
  })();
  return {
    element: h("div", { class: "page" }, tabs, faults, note, table),
    alarms(alarms: Alarm[]) {
      tabs.replaceChildren(alarmTabs("commands", alarms, plant));
    },
    close() {
      open = false;
    },
  };
}
