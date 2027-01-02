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
  /** The tags that are shown large beside it. */
  cards: string[];
}

/** A measure has a unit and digits, a state has names. */
export interface Tag {
  id: string;
  owner: string;
  label: string;
  unit?: string;
  digits?: number;
  low?: number;
  high?: number;
  states?: string[];
  source?: string;
}

export interface Plant {
  /** 0 as long as nothing was applied. */
  revision: number;
  /** Whether values are kept. */
  history: boolean;
  /** Whether energy is measured and kept. */
  energy?: boolean;
  /** Whether there are reports to read. */
  reports?: boolean;
  /** Whether something has to be done on the machines. */
  services?: boolean;
  /** Whether the values are calculated. */
  simulated: boolean;
  /** What a person may ask an equipment to do. */
  commands: { equipment: string; command: string }[];
  label: string;
  units: Unit[];
  screens: Screen[];
  equipment: { id: string; label: string; kind: string; photo?: true }[];
  tags: Tag[];
  /** With a limit where it is a number. */
  alarms: { id: string; tag: string; priority: Priority; text: string; limit?: number; side?: "below" | "above" }[];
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

export class Refused extends Error {
  readonly status: number;

  constructor(status: number, reason: string) {
    super(reason);
    this.status = status;
  }
}

/** Sends an object; the answer to a refusal is its reason. */
export async function postJson(address: string, body: object): Promise<void> {
  await post(address, body);
}

/** The same where the answer matters. */
export async function sendJson<T>(address: string, body: object): Promise<T> {
  return JSON.parse(await post(address, body)) as T;
}

async function post(address: string, body: object): Promise<string> {
  const headers = { "Content-Type": "application/json" };
  const answer = await fetch(address, { method: "POST", headers, body: JSON.stringify(body) });
  const text = await answer.text();
  if (!answer.ok) throw new Refused(answer.status, text.trim());
  return text;
}

/** Whether an alarm holds now and nobody has silenced it. */
export function isOn(alarm: Alarm): boolean {
  return (alarm.state === "active" || alarm.state === "acknowledged") && alarm.shelved_until === undefined;
}
