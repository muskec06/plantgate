// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The playground: a text on the left, its plant on the right, no server.

import { h } from "../../web/src/dom.js";
import { legend } from "../../web/src/legend.js";
import { patch } from "../../web/src/patch.js";
import { applyMotion, applyTheme, language, remember, theme } from "../../web/src/settings.js";
import { LANGUAGES, setLanguage } from "../../web/src/text.js";
import { type Zoom, zoomable } from "../../web/src/zoom.js";
import type { Work } from "./bench.js";
import { type Key, speak, t } from "./text.js";

const EXAMPLES = ["hydraulic-unit", "pump-station", "solar-small", "well-field", "factory-supply"];
const SPEEDS = [1, 10, 60];
/** Milliseconds between two pictures, after the last key, and until the worker is given up. */
const [PICTURE, REST, PATIENCE] = [500, 300, 8_000];
const EVENTS = 200;

interface Mistake { line: number; column: number; error: boolean; code: string; message: string; hint: string | null }
interface Equipment { id: string; label: string; actions: string[] }
interface Read { good: boolean; mistakes: Mistake[]; screens: { id: string; title: string }[]; equipment: Equipment[] }
interface Step { time: number; events: string[]; alarms: { id: string; priority: string; text: string }[] }

const ACTIONS: Record<string, Key> = {
  start: "start", stop: "stop", trip: "trip", reset: "reset", open: "open", close: "close", auto: "automatic",
};

/** The worker. One that says nothing for long, or breaks, is replaced by a new one. */
class Bench {
  private worker = this.begin();
  private waiting = new Map<number, { resolve: (text: string) => void; reject: (error: Error) => void }>();
  private count = 0;

  private begin(): Worker {
    const worker = new Worker(new URL("./bench.js", import.meta.url), { type: "module" });
    worker.addEventListener("message", (event: MessageEvent<[number, string | undefined, string?]>) => {
      const [number, text, error] = event.data;
      const asked = this.waiting.get(number);
      this.waiting.delete(number);
      if (text !== undefined) asked?.resolve(text);
      else asked?.reject(new Error(error));
    });
    return worker;
  }

  ask(name: Work, argument: string | number = 0): Promise<string> {
    const number = ++this.count;
    this.worker.postMessage([number, name, argument]);
    return new Promise((resolve, reject) => {
      const late = setTimeout(() => reject(new Error("too slow")), PATIENCE);
      const done = () => clearTimeout(late);
      this.waiting.set(number, {
        resolve: (text) => (done(), resolve(text)),
        reject: (error) => (done(), reject(error)),
      });
    });
  }

  again(): void {
    this.worker.terminate();
    for (const { reject } of this.waiting.values()) reject(new Error("given up"));
    this.waiting.clear();
    this.worker = this.begin();
  }
}

const bench = new Bench();
const area = h("textarea", { spellcheck: "false", autocapitalize: "off", autocomplete: "off", input: () => changed() });
const state = { running: true, speed: 1, screen: "", device: "", last: "" };
let read: Read | undefined;
let sheet: CSSStyleSheet | undefined;
let events: string[] = [];
let drawing: { host: HTMLElement; svg: SVGSVGElement; zoom: Zoom } | undefined;

const mistakes = h("div", { class: "mistakes", role: "status" });
const stage = h("div", { class: "drawing" });
const alarms = h("ul", { class: "alarms" });
const happened = h("ul", { class: "events" });
const clock = h("span", { class: "clock" });
const note = h("span", { class: "warning" });
const screens = h("select", { change: () => ((state.screen = screens.value), void look(0)) });
const devices = h("select", { change: () => ((state.device = devices.value), buttons()) });
const actions = h("span", { class: "actions" });

/** One thing after the other: a picture is never of another plant than the text beside it. */
let line: Promise<unknown> = Promise.resolve();
function queue(work: () => Promise<void>): Promise<void> {
  const next = line.then(work).catch(async (error: unknown) => {
    console.warn(String(error));
    bench.again();
    mistakes.removeAttribute("aria-busy");
    mistakes.replaceChildren();
    events = [];
    // the text before the one that was too much
    try {
      read = JSON.parse(await bench.ask("read", state.last)) as Read;
      note.textContent = t("gaveUp");
    } catch {
      state.running = false;
      note.textContent = t("failed");
    }
  });
  line = next;
  return next;
}

function parsed(text: string): SVGSVGElement | undefined {
  const root = new DOMParser().parseFromString(text, "image/svg+xml").documentElement;
  const node = document.importNode(root, true);
  return node instanceof SVGSVGElement ? node : undefined;
}

/** Puts a picture in place; the same drawing with other values keeps its zoom. */
function show(text: string, fresh: boolean): void {
  const svg = parsed(text);
  if (svg === undefined) return stage.replaceChildren();
  if (!fresh && drawing) {
    const [olds, news] = [[...drawing.svg.children], [...svg.children]];
    if (olds.length === news.length) olds.forEach((old, i) => patch(old, news[i] as Element));
    else drawing.svg.replaceChildren(...svg.childNodes);
    return;
  }
  const host = h("div", { class: "screen", tabindex: "0", role: "group", "aria-label": state.screen });
  host.dataset["theme"] = document.documentElement.dataset["theme"] ?? "light";
  host.dataset["motion"] = document.documentElement.dataset["motion"] ?? "off";
  const root = host.attachShadow({ mode: "open" });
  if (sheet) root.adoptedStyleSheets = [sheet];
  root.append(svg);
  const lines = legend(svg);
  stage.replaceChildren(host, ...(lines ? [lines] : []));
  drawing = { host, svg, zoom: zoomable(host, svg) };
  host.addEventListener("click", (event) => {
    if (drawing?.zoom.moved()) return;
    const hit = root.elementsFromPoint(event.clientX, event.clientY);
    const ids = hit.map((e) => e.closest("[data-id]")?.getAttribute("data-id"));
    const screen = read?.screens.find((s) => s.id !== state.screen && ids.includes(s.id));
    const device = read?.equipment.find((e) => ids.includes(e.id));
    if (device) {
      devices.value = state.device = device.id;
      buttons();
    } else if (screen) {
      screens.value = state.screen = screen.id;
      void look(0);
    }
  });
}

let shown = "";
function look(seconds: number): Promise<void> {
  return queue(async () => {
    const step = JSON.parse(await bench.ask("step", seconds)) as Step | null;
    if (step === null) return;
    const text = await bench.ask("draw", state.screen);
    // the first line has the size of the drawing
    const what = `${state.screen} ${text.slice(0, text.indexOf(">"))}`;
    show(text, what !== shown);
    shown = what;
    clock.textContent = `${t("time")}: ${step.time.toFixed(0)} s`;
    const on = step.alarms.map((a) => h("li", { class: a.priority }, `${a.id} ${a.text}`));
    alarms.replaceChildren(...(on.length > 0 ? on : [h("li", {}, t("noAlarm"))]));
    events = [...step.events.reverse(), ...events].slice(0, EVENTS);
    happened.replaceChildren(...events.map((e) => h("li", {}, e)));
  });
}

function fill(select: HTMLSelectElement, list: [string, string][], wanted: string): string {
  select.replaceChildren(...list.map(([value, label]) => h("option", { value }, label)));
  const there = list.some(([value]) => value === wanted);
  select.value = there ? wanted : (list[0]?.[0] ?? "");
  return select.value;
}

function buttons(): void {
  const device = read?.equipment.find((e) => e.id === state.device);
  const act = (word: string) =>
    queue(async () => void (await bench.ask("act", `${word} ${state.device}`))).then(() => look(0));
  const all = device?.actions.map((word) => {
    const key = ACTIONS[word];
    return h("button", { type: "button", click: () => void act(word) }, key ? t(key) : word);
  });
  actions.replaceChildren(...(all ?? []));
}

function list(): void {
  if (read === undefined) return;
  const go = (mistake: Mistake) => {
    const lines = area.value.split("\n");
    const start = lines.slice(0, mistake.line - 1).reduce((sum, l) => sum + l.length + 1, 0);
    area.focus();
    area.setSelectionRange(start, start + (lines[mistake.line - 1]?.length ?? 0));
    const height = area.scrollHeight / lines.length;
    area.scrollTop = (mistake.line - 5) * height;
  };
  const one = (m: Mistake) =>
    h("li", {}, h("button", { type: "button", class: m.error ? "error" : "warning", click: () => go(m) },
      `${m.line}:${m.column} ${m.code} ${m.message}`, m.hint && h("span", { class: "hint" }, m.hint)));
  mistakes.replaceChildren(
    read.mistakes.length > 0 ? h("ul", {}, ...read.mistakes.map(one)) : h("span", { class: "good" }, t("noMistakes")),
  );
  note.textContent = read.good || read.screens.length === 0 ? "" : t("before");
}

function take(): Promise<void> {
  const text = area.value;
  return queue(async () => {
    mistakes.setAttribute("aria-busy", "true");
    const answer = JSON.parse(await bench.ask("read", text)) as Read;
    mistakes.removeAttribute("aria-busy");
    read = answer;
    if (read.good) state.last = text;
    list();
    state.screen = fill(screens, read.screens.map((s) => [s.id, `${s.id} ${s.title}`]), state.screen);
    state.device = fill(devices, read.equipment.map((e) => [e.id, `${e.id} ${e.label}`]), state.device);
    buttons();
  }).then(() => look(0));
}

let typing: ReturnType<typeof setTimeout> | undefined;
function changed(): void {
  clearTimeout(typing);
  typing = setTimeout(() => void take(), REST);
}

async function example(name: string): Promise<void> {
  const answer = await fetch(`examples/${name}.plant`);
  if (!answer.ok) throw new Error(`${name}: ${answer.status}`);
  area.value = await answer.text();
  area.scrollTop = 0;
  events = [];
  shown = "";
  await take();
}

function page(): void {
  speak(language());
  setLanguage(language());
  applyTheme();
  applyMotion(state.running);
  area.setAttribute("aria-label", t("plantText"));
  screens.setAttribute("aria-label", t("screen"));
  devices.setAttribute("aria-label", t("equipment"));
  const choose = (label: Key, names: readonly (readonly [string, string])[], value: string, then: (value: string) => void) => {
    const select = h("select", { "aria-label": t(label), title: t(label), change: () => then(select.value) });
    fill(select, names.map(([v, l]) => [v, l]), value);
    return select;
  };
  const pause = h("button", { type: "button", class: "run" }, t(state.running ? "pause" : "run"));
  pause.addEventListener("click", () => {
    state.running = !state.running;
    applyMotion(state.running);
    pause.textContent = t(state.running ? "pause" : "run");
  });
  const again = () => {
    events = [];
    void queue(async () => void (await bench.ask("restart"))).then(() => look(0));
  };
  const chosen = document.querySelector<HTMLSelectElement>(".example")?.value ?? EXAMPLES[0] ?? "";
  const examples = choose("example", EXAMPLES.map((e) => [e, e] as const), chosen, (name) => void example(name).catch(broken));
  examples.classList.add("example");
  document.body.replaceChildren(
    h("header", { class: "bar" },
      h("h1", {}, "stationowl"), examples, h("a", { href: "card.txt", target: "_blank", rel: "noopener" }, t("card")),
      h("span", { class: "hint" }, t("local")), h("span", { class: "space" }),
      choose("language", Object.entries(LANGUAGES), language(), (v) => (remember("language", v), page())),
      choose("theme", (["auto", "light", "dark"] as const).map((name) => [name, t(name)] as const), theme(), (v) => (remember("theme", v), applyTheme()))),
    h("main", { class: "text" }, area, mistakes),
    h("section", { class: "plant", "aria-label": t("simulated") },
      h("div", { class: "row" }, screens, pause,
        choose("speed", SPEEDS.map((s) => [`${s}`, `${s}×`] as const), `${state.speed}`, (v) => (state.speed = Number(v))),
        h("button", { type: "button", click: again }, t("restart")), clock, h("span", { class: "hint" }, t("simulated")), note),
      h("div", { class: "row" }, devices, actions),
      stage,
      h("div", { class: "lists" },
        h("section", {}, h("h2", {}, t("alarms")), alarms),
        h("section", {}, h("h2", {}, t("events")), happened))),
  );
  list();
  buttons();
  if (read) void look(0);
}

function broken(error: unknown): void {
  console.warn(String(error));
  note.textContent = t("failed");
}

async function begin(): Promise<void> {
  page();
  mistakes.textContent = t("reading");
  sheet = await new CSSStyleSheet().replace(
    `${await bench.ask("style")}\n:host{display:block;touch-action:none}svg{display:block;width:100%;height:100%}` +
      "text{user-select:none;-webkit-user-select:none}.tile,.end,g[data-id]{cursor:pointer}",
  );
  await example(EXAMPLES[0] ?? "");
  let busy = false;
  setInterval(() => {
    // a slow plant is drawn less often, not later and later
    if (busy || !state.running || document.hidden) return;
    busy = true;
    void look((state.speed * PICTURE) / 1000).finally(() => (busy = false));
  }, PICTURE);
}
void begin().catch(broken);
