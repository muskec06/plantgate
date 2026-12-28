// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The address of a view: #/screen/HPU?mark=HPU/PT1, #/alarms, #/alarms/shelved, #/journal.

export type Route =
  | { view: "screen"; id: string | undefined; mark: string | undefined }
  | { view: "alarms" | "shelved" | "journal" };

export function route(): Route {
  const [path = "", query = ""] = location.hash.replace(/^#/, "").split("?");
  if (path === "/alarms") return { view: "alarms" };
  if (path === "/alarms/shelved") return { view: "shelved" };
  if (path === "/journal") return { view: "journal" };
  const id = /^\/screen\/(.+)$/.exec(path)?.[1];
  const mark = new URLSearchParams(query).get("mark") ?? undefined;
  try {
    // without one: the first screen
    return { view: "screen", id: id === undefined ? undefined : decodeURIComponent(id), mark };
  } catch {
    return { view: "screen", id: "?", mark };
  }
}

export function toScreen(id: string, mark?: string): string {
  return `#/screen/${id}${mark === undefined ? "" : `?mark=${encodeURIComponent(mark)}`}`;
}
