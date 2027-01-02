// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The few measures that say how a screen is doing, large beside it: the value, where it stands
// between the limits of its alarms, and where it comes from. The server says which ones (D-088).
import { PRIORITIES, getJson, isOn } from "./api.js";
import { h } from "./dom.js";
import { gauge, leastHeight, normal, show, subject, turnNeedle } from "./faceplate.js";
import { mark } from "./mark.js";
import { trendDue } from "./past.js";
import { toPast, toScreen } from "./route.js";
import { t } from "./text.js";
import { spanText } from "./trend.js";
const SVG = "http://www.w3.org/2000/svg";
const HOUR = 3_600_000;
/** Of the little trend, in its own units; it is stretched to the width of the card. */
const [WIDE, HIGH] = [240, 40];
/** The last hour as a line, with the normal range behind it. */
function spark(plant, tag, slots, from, to) {
    const values = slots.flatMap((s) => [s.low, s.high, s.last]).filter((v) => v !== null);
    let [low, high] = [Math.min(...values), Math.max(...values)];
    const more = Math.max((high - low) * 0.1, (leastHeight(tag) - (high - low)) / 2);
    [low, high] = [low - more, high + more];
    const x = (at) => (((Math.max(at, from) - from) / (to - from)) * WIDE).toFixed(1);
    const y = (value) => (((high - Math.min(Math.max(value, low), high)) / (high - low)) * HIGH).toFixed(1);
    const svg = document.createElementNS(SVG, "svg");
    svg.setAttribute("viewBox", `0 0 ${WIDE} ${HIGH}`);
    svg.setAttribute("preserveAspectRatio", "none");
    svg.setAttribute("class", "spark");
    svg.setAttribute("aria-hidden", "true");
    const add = (name, d) => {
        const path = document.createElementNS(SVG, "path");
        path.setAttribute("class", name);
        path.setAttribute("d", d);
        svg.append(path);
    };
    const range = normal(plant, tag);
    if (range)
        add("usual", `M0 ${y(range[0])}H${WIDE}V${y(range[1])}H0Z`);
    let line = "";
    slots.forEach((slot, i) => {
        if (slot.last === null)
            return;
        const before = slots[i - 1]?.last ?? null;
        line += `${before === null ? "M" : "L"}${x(slot.time)} ${y(slot.last)}H${x(slots[i + 1]?.time ?? to)}`;
    });
    add("line", line);
    return svg;
}
export function cards(plant, screen, then) {
    const tags = screen.cards.flatMap((id) => plant.tags.find((x) => x.id === id) ?? []);
    if (tags.length === 0)
        return undefined;
    const all = tags.map((tag) => {
        const sign = h("span", { class: "sign-place" });
        const now = h("strong", {}, "—");
        const bar = h("div");
        const trend = h("div", { class: "past" });
        const what = h("p", { class: "what" });
        const short = tag.id.slice(tag.id.lastIndexOf("/") + 1);
        // two levels on one screen: whose?
        const owner = plant.equipment.find((e) => e.id === tag.owner)?.label ?? "";
        const twice = owner !== "" && tags.some((x) => x !== tag && x.label === tag.label);
        const label = tag.label === "" ? short : twice ? `${tag.label}, ${owner}` : tag.label;
        const element = h("a", { class: "card", "data-id": tag.id, href: then ? toPast(screen.id, { open: subject(plant, tag.id) ?? tag.id }) : toScreen(screen.id, undefined, subject(plant, tag.id) ?? tag.id) }, h("span", { class: "of" }, sign, h("span", {}, label), h("span", { class: "short" }, short)), now, what, bar, trend);
        // without a history on the server: what this page has seen
        return { tag, sign, now, bar, trend, what, element, seen: [] };
    });
    const element = h("aside", { class: "cards", "aria-label": t("important") }, ...all.map((c) => c.element));
    let open = true;
    let resting = false;
    const values = async () => {
        const answer = then ? [...then.values.values()] : (await getJson(`/api/values?of=${tags.map((x) => encodeURIComponent(x.id)).join(",")}`)).values;
        for (const value of answer) {
            const card = all.find((c) => c.tag.id === value.tag);
            if (!card)
                continue;
            const { quality } = value;
            const good = quality === "good" && value.value !== null;
            card.now.textContent = value.value === null ? "—" : show(card.tag, value.value);
            card.now.classList.toggle("old", !good);
            if (quality !== "good" && !(then && quality === "none"))
                card.now.textContent += ` ${t(quality)}`;
            turnNeedle(card.bar, gauge(plant, card.tag, value.value));
            const last = good ? value.value : null;
            card.seen.push({ time: Date.now(), last, low: last, high: last });
            if (card.seen.length > HOUR / 1000)
                card.seen.shift();
        }
    };
    const trends = () => Promise.all(all.map(async ({ tag, trend, seen }) => {
        const to = Math.round(then?.at() ?? Date.now());
        const address = `/api/history?tag=${encodeURIComponent(tag.id)}&from=${to - HOUR}&to=${to}&points=120`;
        const slots = plant.history ? (await getJson(address)).slots : seen;
        const known = slots.filter((s) => s.last !== null);
        const first = known[0];
        if (!first)
            return trend.replaceChildren();
        // the history is young: what there is, over the whole width
        const from = Math.min(Math.max(first.time, to - HOUR), to - 10_000);
        trend.replaceChildren(spark(plant, tag, slots, from, to), h("span", { class: "ends" }, `−${spanText(Math.round((to - from) / 10_000) * 10_000)}`));
    }));
    void (async () => {
        const due = then && trendDue(then);
        for (let turn = 0; open; turn++) {
            // while the connection is lost the link asks, nobody else
            const lost = element.closest(".view.old") !== null;
            if (!resting && !lost && !document.hidden) {
                try {
                    await values();
                    if (due ? due() : turn % 5 === 0)
                        await trends();
                }
                catch {
                    // the bar says that the connection is lost
                }
            }
            await (then?.next() ?? new Promise((done) => window.setTimeout(done, 1000)));
        }
    })();
    return {
        element,
        alarms(alarms) {
            for (const { tag, sign, what, element } of all) {
                const own = alarms.filter((a) => a.tag === tag.id && isOn(a));
                const worst = PRIORITIES.map((p) => own.find((a) => a.priority === p)).find((a) => a !== undefined);
                element.className = worst ? `card bad ${worst.priority}` : "card";
                sign.replaceChildren(...(worst ? [mark(worst.priority, true)] : []));
                what.textContent = worst?.text ?? "";
            }
        },
        rest(now) {
            resting = now;
            element.hidden = now;
        },
        close() {
            open = false;
        },
    };
}
