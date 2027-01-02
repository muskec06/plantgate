// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// Values over time as steps: a value holds until the next one. Around the line the lowest and
// highest value of each slot, so that a short peak is seen; nothing where nothing was known.
import { h } from "./dom.js";
import { number, time } from "./text.js";
const SVG = "http://www.w3.org/2000/svg";
const [LEFT, RIGHT, TOP, BOTTOM] = [58, 10, 8, 20];
function s(name, attributes, text) {
    const element = document.createElementNS(SVG, name);
    for (const [key, value] of Object.entries(attributes))
        element.setAttribute(key, String(value));
    if (text !== undefined)
        element.textContent = text;
    return element;
}
/** Round numbers inside a range, about `count` of them. */
export function ticks(low, high, count) {
    const rough = (high - low) / count;
    const power = 10 ** Math.floor(Math.log10(rough));
    const step = ([1, 2, 5].find((n) => n * power >= rough) ?? 10) * power;
    const out = [];
    for (let n = Math.ceil(low / step - 1e-9); n * step <= high + step * 1e-9; n++)
        out.push(Number((n * step).toPrecision(12)));
    return out;
}
const SECOND = 1000;
const TIMES = [1, 2, 5, 10, 30, 60, 120, 300, 600, 1800, 3600, 7200, 14_400, 21_600, 43_200, 86_400, 172_800, 604_800];
/** Moments on the clock of this computer. */
export function moments(from, to, count) {
    const step = (TIMES.find((n) => n * SECOND >= (to - from) / count) ?? 2_592_000) * SECOND;
    const shift = new Date(from).getTimezoneOffset() * 60 * SECOND;
    const two = (n) => String(n).padStart(2, "0");
    const out = [];
    for (let at = Math.ceil((from - shift) / step) * step + shift; at <= to; at += step) {
        const d = new Date(at);
        const clock = `${two(d.getHours())}:${two(d.getMinutes())}`;
        const label = step >= 86_400 * SECOND ? `${two(d.getDate())}.${two(d.getMonth() + 1)}` : step < 60 * SECOND ? `${clock}:${two(d.getSeconds())}` : clock;
        out.push({ at, label });
    }
    return out;
}
/** The slot that tells the value at a time. */
export function slotAt(slots, at) {
    let [low, high] = [0, slots.length];
    while (low < high) {
        const middle = (low + high) >> 1;
        if ((slots[middle]?.time ?? 0) <= at)
            low = middle + 1;
        else
            high = middle;
    }
    return slots[low - 1];
}
function domain(series, frame) {
    if (frame.states)
        return [-0.3, frame.states.length - 0.7];
    let [low, high] = [Infinity, -Infinity];
    for (const { slots } of series) {
        for (const slot of slots) {
            low = Math.min(low, slot.low ?? Infinity);
            high = Math.max(high, slot.high ?? -Infinity);
        }
    }
    if (low > high)
        [low, high] = [0, 1];
    const more = Math.max((high - low) * 0.08, (frame.least - (high - low)) / 2);
    return [low - more, high + more];
}
/** A chart that can be drawn again while somebody reads it. */
export class Chart {
    element;
    picture = document.createElementNS(SVG, "svg");
    cursor = s("line", { class: "cursor", visibility: "hidden" });
    readout = h("div", { class: "readout", hidden: true });
    series = [];
    frame = { from: 0, to: 1, width: 0, height: 0, least: 1, limits: [] };
    /** Where the cursor is. */
    at;
    /** `moved` hears where the reader has put the cursor. */
    constructor(moved = () => undefined) {
        this.picture.setAttribute("role", "img");
        this.element = h("div", { class: "chart", tabindex: "0", role: "group" });
        this.element.append(this.picture, this.readout);
        const put = (at) => {
            this.point(at);
            moved(this.at);
        };
        this.element.addEventListener("pointermove", (event) => put(this.timeAt(event.clientX)));
        this.element.addEventListener("pointerleave", () => put(undefined));
        this.element.addEventListener("blur", () => put(undefined));
        this.element.addEventListener("keydown", (event) => {
            const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
            if (step === undefined || event.ctrlKey || event.altKey || event.metaKey)
                return;
            event.preventDefault();
            const { from, to } = this.frame;
            put((this.at ?? to) + (step * (to - from)) / 50);
        });
    }
    x(at) {
        const { from, to, width } = this.frame;
        return LEFT + ((at - from) / (to - from)) * (width - LEFT - RIGHT);
    }
    /** The time at a place of the window. */
    timeAt(clientX) {
        const { from, to, width } = this.frame;
        return from + ((clientX - this.picture.getBoundingClientRect().left - LEFT) / (width - LEFT - RIGHT)) * (to - from);
    }
    /** Where the cursor is, if it is there. */
    chosen() {
        return this.at;
    }
    /** Puts the cursor to a time and tells the values there. */
    point(wanted) {
        const { from, to, width } = this.frame;
        this.at = wanted === undefined ? undefined : Math.min(Math.max(wanted, from), to);
        this.readout.hidden = this.at === undefined;
        this.cursor.setAttribute("visibility", this.at === undefined ? "hidden" : "visible");
        if (this.at === undefined)
            return;
        const at = this.at;
        const px = this.x(at);
        this.cursor.setAttribute("x1", px.toFixed(1));
        this.cursor.setAttribute("x2", px.toFixed(1));
        const rows = this.series.map((one) => {
            const slot = slotAt(one.slots, at);
            const value = slot?.last ?? null;
            const spread = slot && slot.low !== null && slot.high !== null && slot.high > slot.low ? ` (${one.show(slot.low)} … ${one.show(slot.high)})` : "";
            return h("div", {}, h("span", { class: `key s${one.colour}` }), h("strong", {}, value === null ? "—" : one.show(value)), spread, ` ${one.name}`);
        });
        this.readout.replaceChildren(h("div", {}, time(at)), ...rows);
        // on the side with more room
        const left = px < width / 2;
        this.readout.style.left = left ? `${px + 8}px` : "auto";
        this.readout.style.right = left ? "auto" : `${width - px + 8}px`;
    }
    draw(series, frame) {
        this.series = series;
        this.frame = frame;
        const { from, to, width, height, states } = frame;
        const [low, high] = domain(series, frame);
        const x = (at) => this.x(at);
        const y = (value) => TOP + ((high - value) / (high - low)) * (height - TOP - BOTTOM);
        const n = (value) => value.toFixed(1);
        const label = series.map((one) => one.name).join(", ");
        this.element.setAttribute("aria-label", label);
        const svg = this.picture;
        svg.setAttribute("aria-label", label);
        svg.setAttribute("width", String(width));
        svg.setAttribute("height", String(height));
        svg.replaceChildren();
        const lines = states ? states.map((_, i) => i) : ticks(low, high, Math.max(2, height / 45));
        const digits = Math.max(0, ...lines.map((v) => String(v).split(".")[1]?.length ?? 0));
        for (const value of lines) {
            svg.append(s("line", { class: "grid", x1: LEFT, x2: width - RIGHT, y1: n(y(value)), y2: n(y(value)) }));
            const name = states ? (states[value] ?? "") : number(value, digits);
            const short = name.length > 9 ? `${name.slice(0, 8)}…` : name;
            svg.append(s("text", { class: "axis", x: LEFT - 6, y: n(y(value) + 4), "text-anchor": "end" }, short));
        }
        for (const { at, label } of moments(from, to, Math.max(2, width / 90))) {
            // a label that would stick out at an edge is left out
            if (x(at) > LEFT + 12 && x(at) < width - 24)
                svg.append(s("text", { class: "axis", x: n(x(at)), y: height - 5, "text-anchor": "middle" }, label));
        }
        for (const limit of frame.limits) {
            if (limit.value <= low || limit.value >= high)
                continue;
            svg.append(s("line", { class: `limit ${limit.priority}`, x1: LEFT, x2: width - RIGHT, y1: n(y(limit.value)), y2: n(y(limit.value)) }));
        }
        for (const { slots, colour } of series) {
            let line = "";
            let band = "";
            slots.forEach((slot, i) => {
                const start = Math.max(slot.time, from);
                const end = Math.min(slots[i + 1]?.time ?? to, to);
                const before = slots[i - 1]?.last ?? null;
                if (slot.low !== null && slot.high !== null && slot.high > slot.low) {
                    // the slot ends with its last value: its extremes lie before it
                    band += `M${n(x(start))} ${n(y(slot.low))}V${n(y(slot.high))}`;
                }
                if (slot.last === null)
                    return;
                line += `${before === null ? "M" : "L"}${n(x(start))} ${n(y(slot.last))}H${n(x(end))}`;
            });
            svg.append(s("path", { class: `band s${colour}`, d: band }), s("path", { class: `trend s${colour}`, d: line }));
        }
        this.cursor.setAttribute("y1", String(TOP));
        this.cursor.setAttribute("y2", String(height - BOTTOM));
        svg.append(this.cursor);
        this.point(this.at);
    }
}
