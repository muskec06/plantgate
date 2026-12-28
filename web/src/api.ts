// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// What the server says, see GET /api.

export const PRIORITIES = ["urgent", "high", "medium", "low"] as const;
export type Priority = (typeof PRIORITIES)[number];

export interface Unit {
  id: string;
  label: string;
}

export interface Screen {
  id: string;
  title: string;
  svg: string;
}

export interface Plant {
  label: string;
  units: Unit[];
  screens: Screen[];
  alarms: { id: string; tag: string; priority: Priority; text: string }[];
}

export interface Alarm {
  id: string;
  tag: string;
  priority: Priority;
  text: string;
  state: "normal" | "active" | "acknowledged" | "returned";
  since: number;
  known: boolean;
  shelved_until?: number;
}

export async function getText(address: string): Promise<string> {
  const answer = await fetch(address);
  if (!answer.ok) throw new Error(`${address}: ${answer.status} ${(await answer.text()).trim()}`);
  return answer.text();
}

export async function getJson<T>(address: string): Promise<T> {
  return JSON.parse(await getText(address)) as T;
}

/** Sends an object; the answer to a refusal is its reason. */
export async function postJson(address: string, body: object): Promise<void> {
  const headers = { "Content-Type": "application/json" };
  const answer = await fetch(address, { method: "POST", headers, body: JSON.stringify(body) });
  if (!answer.ok) throw new Error((await answer.text()).trim());
}

/** Whether an alarm holds now and nobody has silenced it. */
export function isOn(alarm: Alarm): boolean {
  return (alarm.state === "active" || alarm.state === "acknowledged") && alarm.shelved_until === undefined;
}
