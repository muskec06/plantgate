// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The plants that have run here: who changed them, when, why, and what was different.

import { getJson } from "./api.js";
import { h } from "./dom.js";
import { t, time } from "./text.js";

interface Revision {
  revision: number;
  time: string;
  by: string;
  reason: string;
}

/** What a change did, asked for when somebody unfolds it. */
function changes(number: number): HTMLElement {
  const place = h("div");
  const load = async () => {
    try {
      const all = (await getJson<{ differences: { text: string; meaning?: string }[] }>(`/api/plan?old=${number - 1}&new=${number}`)).differences;
      const meanings = all.flatMap((d) => (d.meaning === undefined ? [] : [h("li", {}, d.meaning)]));
      const lines = all.map((d) => d.text).join("\n");
      place.replaceChildren(
        ...(meanings.length > 0 ? [h("ul", {}, ...meanings)] : []),
        lines === "" ? h("p", {}, t("noDifference")) : h("pre", {}, lines),
      );
    } catch (error) {
      place.replaceChildren(h("p", { role: "alert" }, `${t("failed")} ${String(error)}`));
    }
  };
  const fold = h("details", {}, h("summary", {}, t("differences")), place) as HTMLDetailsElement;
  fold.addEventListener("toggle", () => {
    if (fold.open && place.children.length === 0) void load();
  });
  return fold;
}

export function revisionView(): { element: HTMLElement } {
  const body = h("tbody");
  const note = h("p", { role: "status" }, t("loading"));
  const heads = [t("revision"), t("time"), t("by"), t("reason"), ""];
  const table = h("table", { class: "alarms" }, h("thead", {}, h("tr", {}, ...heads.map((x) => h("th", { scope: "col" }, x)))), body);
  table.hidden = true;
  const load = async () => {
    try {
      const { revisions } = await getJson<{ revisions: Revision[] }>("/api/revisions");
      const row = (r: Revision) =>
        h(
          "tr",
          {},
          h("td", {}, String(r.revision)),
          h("td", {}, h("time", { datetime: r.time }, time(Date.parse(r.time)))),
          h("td", {}, r.by),
          h("td", {}, r.reason),
          h("td", {}, ...(r.revision > 1 ? [changes(r.revision)] : [])),
        );
      body.replaceChildren(...revisions.reverse().map(row));
      table.hidden = revisions.length === 0;
      note.textContent = revisions.length === 0 ? t("noRevision") : "";
    } catch (error) {
      note.textContent = `${t("failed")} ${String(error)}`;
    }
  };
  void load();
  return { element: h("section", { class: "page" }, h("h2", {}, t("revisions")), note, table) };
}
