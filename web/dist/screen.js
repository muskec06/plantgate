// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// A process screen. It lives in a shadow tree, so its styles and those of the page do not meet.
// What it shows is decided by the server alone: it sends ready groups, and they are put in place.
import { getText } from "./api.js";
import { cards } from "./cards.js";
import { h } from "./dom.js";
import { faceplate, subject } from "./faceplate.js";
import { legend } from "./legend.js";
import { patch } from "./patch.js";
import { toPast, toScreen } from "./route.js";
import { t, told } from "./text.js";
import { screenOf } from "./tree.js";
import { zoomable } from "./zoom.js";
const MORE = `
/* without a connection nobody knows that something is still dead */
:host([data-old]) .volt{stroke:var(--ink);stroke-width:2.5;stroke-dasharray:1 6;stroke-linecap:round}
:host([data-old]) .earth{display:none}
:host{display:block;height:100%;touch-action:none}
svg{display:block;width:100%;height:100%}
.tile,.end,g[tabindex]{cursor:pointer}
text{user-select:none;-webkit-user-select:none}
.tile:hover,.end:hover{stroke-width:2}
g[tabindex]:hover .body,g[tabindex]:hover .field{stroke:var(--value);stroke-width:2}
.marked .field{stroke:var(--value);stroke-width:4;paint-order:stroke}
g:focus-visible{outline:none}
g:focus-visible .body,g:focus-visible .field,.tile:focus-visible,.end:focus-visible{outline:none;stroke:var(--value);stroke-width:3}`;
let sheet;
function style() {
    sheet ??= getText("/app/screen.css").then((text) => new CSSStyleSheet().replace(text + MORE));
    // a failure is not kept
    sheet.catch(() => (sheet = undefined));
    return sheet;
}
/** The elements of a piece of SVG as nodes of this document. */
function read(text) {
    const whole = `<svg xmlns="http://www.w3.org/2000/svg">${text}</svg>`;
    const parsed = new DOMParser().parseFromString(whole, "image/svg+xml").documentElement;
    return [...document.importNode(parsed, true).children];
}
/** With `then` it shows what was, and every way from it leads to what was. */
export async function screenView(plant, screen, then) {
    const to = (id, open) => (then ? toPast(id, { open }) : toScreen(id, undefined, open));
    const [css, text] = await Promise.all([style(), getText(told(`${screen.svg}?style=0`))]);
    const host = h("div", { class: "screen", tabindex: "0", role: "group", "aria-label": screen.title });
    // the styles inside follow the page
    host.dataset["theme"] = document.documentElement.dataset["theme"] ?? "light";
    host.dataset["motion"] = document.documentElement.dataset["motion"] ?? "off";
    if (document.documentElement.dataset["old"] !== undefined)
        host.dataset["old"] = "";
    const root = host.attachShadow({ mode: "open" });
    root.adoptedStyleSheets = [css];
    const svg = read(text)[0];
    if (!(svg instanceof SVGSVGElement))
        throw new Error(`${screen.svg} is no drawing`);
    // a group of links and texts, not one picture
    svg.setAttribute("role", "group");
    root.append(svg);
    const groups = new Map();
    for (const group of svg.querySelectorAll("g[data-id]")) {
        const id = group.getAttribute("data-id") ?? "";
        groups.set(id, [...(groups.get(id) ?? []), group]);
    }
    /** Lets a group be reached and opened, where there is something to open. */
    const ready = (group) => {
        const id = group.getAttribute("data-id") ?? "";
        if (subject(plant, id) === undefined)
            return;
        group.setAttribute("tabindex", "0");
        group.setAttribute("role", "button");
        group.setAttribute("aria-label", group.querySelector(".value") ? `${id} ${group.querySelector(".value")?.textContent}` : id);
    };
    for (const group of svg.querySelectorAll("g[data-id]"))
        ready(group);
    const show = (id) => {
        const about = subject(plant, id);
        if (about !== undefined)
            location.hash = to(screen.id, about);
    };
    const zoom = zoomable(host, svg);
    const go = (place) => {
        const target = screenOf(plant, place.getAttribute("data-id") ?? "");
        if (target !== undefined && target !== screen.id)
            location.hash = to(target);
    };
    for (const place of svg.querySelectorAll(".tile,.end")) {
        place.setAttribute("role", "link");
        place.setAttribute("tabindex", "0");
        place.setAttribute("aria-label", place.getAttribute("data-id") ?? "");
        place.addEventListener("keydown", (event) => event.key === "Enter" && go(place));
    }
    host.addEventListener("click", (event) => {
        if (zoom.moved())
            return;
        // the texts and values of a tile lie above it
        const place = root.elementsFromPoint(event.clientX, event.clientY).find((e) => e.matches(".tile,.end"));
        if (place)
            go(place);
        const group = root.elementsFromPoint(event.clientX, event.clientY).map((e) => e.closest("g[data-id]")).find((g) => g !== null);
        if (!place && group)
            show(group.getAttribute("data-id") ?? "");
    });
    svg.addEventListener("keydown", (event) => {
        const group = event.target.closest("g[tabindex]");
        if (!group || (event.key !== "Enter" && event.key !== " "))
            return;
        event.preventDefault();
        show(group.getAttribute("data-id") ?? "");
    });
    const button = (sign, label, factor) => h("button", { type: "button", title: label, "aria-label": label, click: () => zoom.by(factor) }, sign);
    const buttons = h("div", { class: "zoom" }, button("+", t("closer"), 1.25), button("−", t("wider"), 0.8), button("⤢", t("whole")));
    let marked;
    let plate;
    let alarms = [];
    const stage = h("div", { class: "stage" }, h("div", { class: "drawing" }, host, legend(svg), buttons));
    const large = cards(plant, screen, then);
    if (large)
        stage.append(large.element);
    const leave = () => {
        plate?.view.close();
        plate?.view.element.remove();
        plate = undefined;
        large?.rest(false);
    };
    return {
        element: stage,
        at(mark, open) {
            for (const group of groups.get(marked ?? "") ?? [])
                group.classList.remove("marked");
            marked = mark;
            for (const group of groups.get(marked ?? "") ?? [])
                group.classList.add("marked");
            if (plate?.id === open)
                return;
            leave();
            if (open === undefined || subject(plant, open) !== open)
                return;
            const view = faceplate(plant, open, () => {
                location.hash = to(screen.id);
                const from = groups.get(open)?.[0];
                if (from instanceof SVGElement)
                    from.focus();
            }, then);
            plate = { id: open, view };
            view.alarms(alarms);
            large?.rest(true);
            stage.append(view.element);
        },
        alarms(now) {
            alarms = now;
            large?.alarms(now);
            plate?.view.alarms(now);
        },
        close() {
            leave();
            large?.close();
        },
        draw(parts) {
            for (const { id, svg: text } of parts) {
                const next = read(text)[0];
                if (!next)
                    continue;
                const news = (groups.get(id) ?? []).map((old) => {
                    const focused = root.activeElement === old;
                    const copy = patch(old, next.cloneNode(true));
                    if (id === marked)
                        copy.classList.add("marked");
                    ready(copy);
                    if (focused && copy !== old && copy instanceof SVGElement)
                        copy.focus();
                    return copy;
                });
                groups.set(id, news);
            }
        },
    };
}
