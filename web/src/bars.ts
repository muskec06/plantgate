// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// Amounts beside each other, divided by period one on the other. Where not all was seen the place is
// hatched, so that a small bar is not taken for little use.

import { ticks } from "./chart.js";
import { h } from "./dom.js";
import { number, t } from "./text.js";

export interface Bar {
  /** Under the bar. */
  short: string;
  /** Above what the reader points at. */
  long: string;
  /** One for each name. */
  values: number[];
  /** What else is to say. */
  notes: string[];
  /** Whether some of it was not seen. */
  partly: boolean;
}

export interface Name {
  text: string;
  /** 1 to 8, or 0 for the rest. It belongs to the name, also where others are missing. */
  colour: number;
}

const SVG = "http://www.w3.org/2000/svg";
const [LEFT, RIGHT, TOP, BOTTOM, HEIGHT] = [58, 10, 12, 22, 240];
/** No bar is thicker, and so much is free between two. */
const [THICK, FREE] = [24, 2];

function s(name: string, attributes: Record<string, string | number>, text?: string): SVGElement {
  const element = document.createElementNS(SVG, name);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, String(value));
  if (text !== undefined) element.textContent = text;
  return element;
}

/** From `a` to `b`, which has round corners when it is the end. */
function shape(x: number, wide: number, a: number, b: number, end: boolean): string {
  const r = end ? Math.min(4, wide / 2, Math.abs(a - b)) : 0;
  const d = b < a ? r : -r;
  const n = (v: number) => v.toFixed(1);
  return `M${n(x)} ${n(a)}V${n(b + d)}Q${n(x)} ${n(b)} ${n(x + r)} ${n(b)}H${n(x + wide - r)}Q${n(x + wide)} ${n(b)} ${n(x + wide)} ${n(b + d)}V${n(a)}Z`;
}

export class Bars {
  readonly element: HTMLElement;
  private readonly picture = document.createElementNS(SVG, "svg");
  private readonly readout = h("div", { class: "readout", hidden: true });
  private bars: Bar[] = [];
  private names: Name[] = [];
  private width = 0;
  private at: number | undefined;

  constructor() {
    this.picture.setAttribute("role", "img");
    this.element = h("div", { class: "chart bars", tabindex: "0", role: "group" });
    this.element.append(this.picture, this.readout);
    this.element.addEventListener("pointermove", (event) => {
      const x = event.clientX - this.picture.getBoundingClientRect().left - LEFT;
      this.point(Math.floor(x / this.step()));
    });
    this.element.addEventListener("pointerleave", () => this.point(undefined));
    this.element.addEventListener("blur", () => this.point(undefined));
    this.element.addEventListener("keydown", (event) => {
      const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
      if (step === undefined || event.ctrlKey || event.altKey || event.metaKey) return;
      event.preventDefault();
      const next = this.at === undefined ? (step > 0 ? 0 : this.bars.length - 1) : this.at + step;
      this.point(Math.min(Math.max(next, 0), this.bars.length - 1));
    });
  }

  private step(): number {
    return (this.width - LEFT - RIGHT) / Math.max(1, this.bars.length);
  }

  private point(at: number | undefined): void {
    const bar = at === undefined ? undefined : this.bars[at];
    this.at = bar && at;
    this.readout.hidden = bar === undefined;
    for (const place of this.picture.querySelectorAll(".place")) place.classList.toggle("here", place.getAttribute("data-at") === String(this.at));
    if (!bar || at === undefined) return;
    const rows = bar.values.map((value, i) => {
      const key = this.names.length > 1 ? h("span", { class: `box s${this.names[i]?.colour}` }) : null;
      return h("div", {}, key, h("strong", {}, `${number(value, 1)} ${t("kwh")}`), ` ${this.names[i]?.text ?? ""}`);
    });
    this.readout.replaceChildren(h("div", {}, bar.long), ...rows, ...bar.notes.map((note) => h("div", {}, note)));
    const px = LEFT + (at + 0.5) * this.step();
    const left = px < this.width / 2;
    this.readout.style.left = left ? `${px + 16}px` : "auto";
    this.readout.style.right = left ? "auto" : `${this.width - px + 16}px`;
  }

  draw(label: string, names: Name[], bars: Bar[], width: number): void {
    this.bars = bars;
    this.names = names;
    this.width = width;
    const svg = this.picture;
    for (const element of [this.element, svg]) element.setAttribute("aria-label", label);
    svg.setAttribute("width", String(width));
    svg.setAttribute("height", String(HEIGHT));
    const hatch = s("pattern", { id: "hatch", width: 6, height: 6, patternUnits: "userSpaceOnUse", patternTransform: "rotate(45)" });
    hatch.append(s("line", { class: "hatch", x1: 0, x2: 0, y1: 0, y2: 6 }));
    svg.replaceChildren(hatch);

    const side = (sign: number) => bars.map((b) => b.values.reduce((sum, v) => sum + Math.max(0, sign * v), 0));
    const [high, low] = [Math.max(0, ...side(1)), -Math.max(0, ...side(-1))];
    const all = high - low || 1;
    const [top, bottom] = [high + (high > 0 || low === 0 ? all * 0.06 : 0), low - (low < 0 ? all * 0.06 : 0)];
    const y = (value: number) => TOP + ((top - value) / (top - bottom)) * (HEIGHT - TOP - BOTTOM);
    const lines = ticks(bottom, top, 4);
    const digits = Math.max(0, ...lines.map((v) => String(v).split(".")[1]?.length ?? 0));
    for (const value of lines) {
      svg.append(s("line", { class: "grid", x1: LEFT, x2: width - RIGHT, y1: y(value), y2: y(value) }));
      svg.append(s("text", { class: "axis", x: LEFT - 6, y: y(value) + 4, "text-anchor": "end" }, number(value, digits)));
    }
    svg.append(s("text", { class: "axis", x: 0, y: TOP }, t("kwh")));

    const step = this.step();
    const thick = Math.max(1, Math.min(THICK, step - FREE));
    const widest = Math.max(1, ...bars.map((b) => b.short.length)) * 7 + 8;
    const every = Math.max(1, Math.ceil(widest / step));
    bars.forEach((bar, i) => {
      const x = LEFT + i * step;
      svg.append(s("rect", { class: "place", "data-at": i, x, y: TOP, width: step, height: HEIGHT - TOP - BOTTOM }));
      if (bar.partly) svg.append(s("rect", { class: "partly", x, y: TOP, width: step, height: HEIGHT - TOP - BOTTOM, fill: "url(#hatch)" }));
      const ends = [0, 0];
      const last = [1, -1].map((sign) => bar.values.reduce((last, v, k) => (v * sign > 0 ? k : last), -1));
      bar.values.forEach((value, k) => {
        if (value === 0) return;
        const way = value > 0 ? 0 : 1;
        const from = ends[way] ?? 0;
        ends[way] = from + value;
        // the surface shows between two parts
        const gap = from === 0 || Math.abs(y(from) - y(from + value)) < 3 ? 0 : value > 0 ? -FREE : FREE;
        svg.append(s("path", { class: `bar s${names[k]?.colour}`, d: shape(x + (step - thick) / 2, thick, y(from) + gap, y(from + value), k === last[way]) }));
      });
      if (i % every === 0) svg.append(s("text", { class: "axis", x: x + step / 2, y: HEIGHT - 6, "text-anchor": "middle" }, bar.short));
    });
    svg.append(s("line", { class: "zero", x1: LEFT, x2: width - RIGHT, y1: y(0), y2: y(0) }));
    this.point(this.at);
  }
}
