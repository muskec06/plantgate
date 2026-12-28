// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// What the server says, see GET /api.
export const PRIORITIES = ["urgent", "high", "medium", "low"];
export async function getText(address) {
    const answer = await fetch(address);
    if (!answer.ok)
        throw new Error(`${address}: ${answer.status} ${(await answer.text()).trim()}`);
    return answer.text();
}
export async function getJson(address) {
    return JSON.parse(await getText(address));
}
export class Refused extends Error {
    status;
    constructor(status, reason) {
        super(reason);
        this.status = status;
    }
}
/** Sends an object; the answer to a refusal is its reason. */
export async function postJson(address, body) {
    const headers = { "Content-Type": "application/json" };
    const answer = await fetch(address, { method: "POST", headers, body: JSON.stringify(body) });
    if (!answer.ok)
        throw new Refused(answer.status, (await answer.text()).trim());
}
/** Whether an alarm holds now and nobody has silenced it. */
export function isOn(alarm) {
    return (alarm.state === "active" || alarm.state === "acknowledged") && alarm.shelved_until === undefined;
}
