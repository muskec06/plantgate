// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The address of a view: #/screen/HPU?mark=HPU/PT1, #/screen/HPU?open=HPU/P1, #/alarms,
// #/alarms/shelved, #/journal, #/commands, #/revisions, #/trend?tags=HPU/PT1,HPU/PT2&seconds=3600&to=1790000000000,
// #/energy?span=day&at=2027-01-02&split=shift&of=LV/F1/Q, #/reports?name=DAILY&at=2027-01-02,
// #/maintenance?of=UTIL/D2/D.

export type Span = "day" | "week" | "month" | "year";

export interface EnergyAt {
  span: Span;
  /** A day in it; the present one without it. */
  at?: string | undefined;
  split?: "shift" | "tariff" | undefined;
  /** The meter whose bars are shown. */
  of?: string | undefined;
}

export interface ReportAt {
  /** The first one of the plant without it. */
  name?: string | undefined;
  /** A day in it; the last one that is over without it. */
  at?: string | undefined;
}

export type Route =
  | { view: "screen"; id: string | undefined; mark: string | undefined; open: string | undefined }
  | { view: "energy"; what: EnergyAt }
  | { view: "reports"; what: ReportAt }
  | { view: "maintenance"; of: string | undefined }
  | { view: "trend"; tags: string[]; span: number; to: number | undefined }
  | { view: "alarms" | "shelved" | "journal" | "commands" | "revisions" };

function dateIn(words: URLSearchParams): string | undefined {
  return /^\d{4}-\d\d-\d\d$/.exec(words.get("at") ?? "")?.[0];
}

export function route(): Route {
  const [path = "", query = ""] = location.hash.replace(/^#/, "").split("?");
  if (path === "/alarms") return { view: "alarms" };
  if (path === "/alarms/shelved") return { view: "shelved" };
  if (path === "/journal") return { view: "journal" };
  if (path === "/commands") return { view: "commands" };
  if (path === "/revisions") return { view: "revisions" };
  if (path === "/energy") {
    const words = new URLSearchParams(query);
    const span = (["day", "week", "month", "year"] as const).find((name) => name === words.get("span")) ?? "day";
    const split = (["shift", "tariff"] as const).find((name) => name === words.get("split"));
    const at = dateIn(words);
    return { view: "energy", what: { span, at, split, of: words.get("of") ?? undefined } };
  }
  if (path === "/reports") {
    const words = new URLSearchParams(query);
    return { view: "reports", what: { name: words.get("name") ?? undefined, at: dateIn(words) } };
  }
  if (path === "/maintenance") return { view: "maintenance", of: new URLSearchParams(query).get("of") ?? undefined };
  if (path === "/trend") {
    const words = new URLSearchParams(query);
    const number = (name: string) => {
      const value = Number(words.get(name) ?? NaN);
      return Number.isFinite(value) && value > 0 ? value : undefined;
    };
    const tags = (words.get("tags") ?? "").split(",").filter((tag) => tag !== "");
    return { view: "trend", tags, span: (number("seconds") ?? 3600) * 1000, to: number("to") };
  }
  const id = /^\/screen\/(.+)$/.exec(path)?.[1];
  const mark = new URLSearchParams(query).get("mark") ?? undefined;
  const open = new URLSearchParams(query).get("open") ?? undefined;
  try {
    // without one: the first screen
    return { view: "screen", id: id === undefined ? undefined : decodeURIComponent(id), mark, open };
  } catch {
    return { view: "screen", id: "?", mark, open };
  }
}

/** Tags over a time that ends now, or at `to`. */
export function toTrend(tags: string[], span: number, to?: number): string {
  const end = to === undefined ? "" : `&to=${Math.round(to)}`;
  return `#/trend?tags=${tags.map(encodeURIComponent).join(",")}&seconds=${Math.round(span / 1000)}${end}`;
}

export function toEnergy({ span, at, split, of }: EnergyAt): string {
  const more = Object.entries({ at, split, of }).map(([key, value]) => (value === undefined ? "" : `&${key}=${encodeURIComponent(value)}`));
  return `#/energy?span=${span}${more.join("")}`;
}

export function toReport({ name, at }: ReportAt): string {
  const words = Object.entries({ name, at }).filter(([, value]) => value !== undefined);
  return `#/reports?${words.map(([key, value]) => `${key}=${encodeURIComponent(value ?? "")}`).join("&")}`;
}

/** With the entries of one equipment. */
export function toMaintenance(of?: string): string {
  return `#/maintenance${of === undefined ? "" : `?of=${encodeURIComponent(of)}`}`;
}

export function toScreen(id: string, mark?: string): string {
  return `#/screen/${id}${mark === undefined ? "" : `?mark=${encodeURIComponent(mark)}`}`;
}
