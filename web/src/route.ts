// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The address of a view: #/screen/HPU?mark=HPU/PT1, #/screen/HPU?open=HPU/P1, #/alarms,
// #/alarms/shelved, #/journal, #/commands, #/revisions, #/trend?tags=HPU/PT1,HPU/PT2&seconds=3600&to=1790000000000.

export type Route =
  | { view: "screen"; id: string | undefined; mark: string | undefined; open: string | undefined }
  | { view: "trend"; tags: string[]; span: number; to: number | undefined }
  | { view: "alarms" | "shelved" | "journal" | "commands" | "revisions" };

export function route(): Route {
  const [path = "", query = ""] = location.hash.replace(/^#/, "").split("?");
  if (path === "/alarms") return { view: "alarms" };
  if (path === "/alarms/shelved") return { view: "shelved" };
  if (path === "/journal") return { view: "journal" };
  if (path === "/commands") return { view: "commands" };
  if (path === "/revisions") return { view: "revisions" };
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

export function toScreen(id: string, mark?: string): string {
  return `#/screen/${id}${mark === undefined ? "" : `?mark=${encodeURIComponent(mark)}`}`;
}
