// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// Up to eight tags over a time of choice. Every unit has a chart and a scale of its own, every
// state too; all charts share the time and the cursor. The address holds what is shown.
import { getJson } from "./api.js";
import { Chart } from "./chart.js";
import { h } from "./dom.js";
import { leastHeight, limitsOf, show } from "./faceplate.js";
import { toPast, toTrend } from "./route.js";
import { t, time } from "./text.js";
import { screenOf } from "./tree.js";
const MOST = 8;
const MINUTE = 60_000;
const DAY = 1440 * MINUTE;
const SPANS = [[10 * MINUTE, "tenMinutes"], [60 * MINUTE, "hour"], [DAY, "day"], [7 * DAY, "week"], [30 * DAY, "month"]];
/** `45 s`, `5 min`, `2.5 h`, `3 d`. */
export function spanText(span) {
    const [size, unit] = span < 2 * MINUTE ? [1000, "s"] : span < 120 * MINUTE ? [MINUTE, "min"] : span < 2 * DAY ? [60 * MINUTE, "h"] : [DAY, "d"];
    return `${Number((span / Number(size)).toFixed(1))} ${unit}`;
}
export function trendView(plant, wanted, startSpan, startTo) {
    let tags = wanted.flatMap((id) => plant.tags.find((x) => x.id === id) ?? []).slice(0, MOST);
    let span = startSpan;
    /** The right edge; without one it moves with the clock. */
    let to = startTo;
    let shown = { from: 0, to: 1 };
    const data = new Map();
    /** A tag keeps its colour until it is taken away. */
    const colours = new Map();
    const charts = new Map();
    const note = h("p", { role: "status" });
    // with nothing chosen: what the screens show large
    const offers = [...new Set(plant.screens.flatMap((s) => s.cards))].slice(0, MOST);
    const choices = h("div", { class: "choices" }, ...offers.map((id) => {
        const label = plant.tags.find((x) => x.id === id)?.label ?? "";
        return h("button", { type: "button", click: () => take(id) }, h("strong", {}, id), ` ${label}`);
    }));
    const names = h("datalist", { id: "tags" }, ...plant.tags.map((x) => h("option", { value: x.id }, x.label)));
    const pick = h("input", { type: "text", list: "tags", "aria-label": t("addTag"), placeholder: t("addTag"), autocomplete: "off" });
    const spans = h("select", { "aria-label": t("window") });
    const live = h("button", { type: "button" }, t("live"));
    const csv = h("button", { type: "button" }, "CSV");
    const button = (sign, label, click) => h("button", { type: "button", title: label, "aria-label": label, click }, sign);
    const plots = h("div", { class: "plots" });
    // a place that was chosen in a chart leads to the screen at that moment
    const then = h("a", { class: "button", hidden: true });
    const choose = (at) => {
        const first = tags[0];
        const screen = first && screenOf(plant, first.id);
        if (!plant.history || screen === undefined || at > Date.now())
            return;
        then.href = toPast(screen, { at, mark: first?.id });
        then.textContent = `${t("showThen")}: ${time(at)}`;
        then.hidden = false;
    };
    const body = h("tbody");
    const heads = ["", t("place"), t("text"), t("lowest"), t("highest"), t("last"), ""];
    const table = h("table", { class: "alarms" }, h("thead", {}, h("tr", {}, ...heads.map((x) => h("th", { scope: "col" }, x)))), body);
    const colour = (tag) => {
        let mine = colours.get(tag.id);
        if (mine === undefined) {
            const used = [...colours.values()];
            mine = [1, 2, 3, 4, 5, 6, 7, 8].find((n) => !used.includes(n)) ?? 8;
            colours.set(tag.id, mine);
        }
        return mine;
    };
    const groupOf = (tag) => (tag.states ? tag.id : `unit ${tag.unit ?? ""}`);
    const cursor = (from, at) => {
        for (const other of charts.values())
            if (other !== from)
                other.point(at);
    };
    const plot = () => {
        const groups = new Map();
        for (const tag of tags)
            groups.set(groupOf(tag), [...(groups.get(groupOf(tag)) ?? []), tag]);
        for (const [key, chart] of charts) {
            if (groups.has(key))
                continue;
            chart.element.remove();
            charts.delete(key);
        }
        const width = Math.max(plots.clientWidth, 240);
        for (const [key, group] of groups) {
            let chart = charts.get(key);
            if (!chart) {
                chart = new Chart((at) => cursor(chart, at));
                charts.set(key, chart);
                plots.append(chart.element);
                movable(chart);
            }
            const first = group[0];
            if (!first)
                continue;
            const series = group.map((tag) => ({ name: tag.id, colour: colour(tag), slots: data.get(tag.id) ?? [], show: (v) => show(tag, v) }));
            const limits = group.length > 2 ? [] : group.flatMap((tag) => limitsOf(plant, tag));
            const height = first.states ? 30 + first.states.length * 20 : 240;
            chart.draw(series, { ...shown, width, height, least: leastHeight(first), limits, ...(first.states ? { states: first.states } : {}) });
        }
        body.replaceChildren(...tags.map((tag) => {
            const slots = data.get(tag.id) ?? [];
            const good = slots.filter((s) => s.low !== null && s.high !== null);
            const value = (v) => (v === null || v === undefined || !Number.isFinite(v) ? "—" : show(tag, v));
            const remove = h("button", { type: "button", "aria-label": `${t("remove")}: ${tag.id}`, title: t("remove") }, "×");
            remove.addEventListener("click", () => {
                tags = tags.filter((x) => x !== tag);
                colours.delete(tag.id);
                plot();
                keep();
                pick.focus();
            });
            return h("tr", { "data-id": tag.id }, h("td", {}, h("span", { class: `key s${colour(tag)}` })), h("td", {}, tag.id), h("td", {}, tag.label), h("td", {}, tag.states ? "" : value(Math.min(...good.map((s) => s.low ?? Infinity)))), h("td", {}, tag.states ? "" : value(Math.max(...good.map((s) => s.high ?? -Infinity)))), h("td", {}, value(slots.at(-1)?.last)), h("td", { class: "actions" }, remove));
        }));
        table.hidden = tags.length === 0;
        choices.hidden = tags.length > 0;
    };
    let writing = 0;
    /** Writes what is shown into the address, without a new entry for every step. */
    const keep = () => {
        // when the hand rests: a browser refuses more than some hundred changes in a short time
        window.clearTimeout(writing);
        writing = window.setTimeout(() => {
            if (open)
                history.replaceState(null, "", toTrend(tags.map((x) => x.id), span, to));
        }, 100);
        const known = SPANS.some(([length]) => length === span);
        const own = known ? [] : [h("option", { value: String(span) }, spanText(span))];
        spans.replaceChildren(...SPANS.map(([length, key]) => h("option", { value: String(length) }, t(key))), ...own);
        spans.value = String(span);
        live.setAttribute("aria-pressed", String(to === undefined));
        if (tags.length === 0)
            note.textContent = t("chooseTags");
    };
    let open = true;
    let turn = 0;
    let timer = 0;
    const load = async () => {
        const mine = ++turn;
        window.clearTimeout(timer);
        if (tags.length > 0) {
            const began = performance.now();
            const end = Math.round(to ?? Date.now());
            const from = Math.round(end - span);
            const points = Math.min(Math.max(Math.round(plots.clientWidth / 2), 200), 1000);
            try {
                const answers = await Promise.all(tags.map(async ({ id }) => {
                    const address = `/api/history?tag=${encodeURIComponent(id)}&from=${from}&to=${end}&points=${points}`;
                    return [id, (await getJson(address)).slots];
                }));
                if (mine !== turn || !open)
                    return;
                for (const [id, slots] of answers)
                    data.set(id, slots);
                shown = { from, to: end };
                note.textContent = "";
                plot();
            }
            catch (error) {
                if (mine !== turn || !open)
                    return;
                note.textContent = `${t("failed")} ${String(error)}`;
            }
            // a long time moves slowly, and a server that has much to read is not asked again at once
            const wait = Math.max(Math.min(Math.max(span / 1000, 1000), 5000), (performance.now() - began) * 10);
            if (to === undefined)
                timer = window.setTimeout(() => void load(), wait);
        }
    };
    let soon = 0;
    /** Shows another time at once, and asks for it when the hand has come to rest. */
    const move = (length, end) => {
        span = Math.min(Math.max(length, 10_000), 366 * DAY);
        // the future is empty: there it goes on live
        to = end === undefined || end >= Date.now() ? undefined : end;
        const edge = to ?? Date.now();
        shown = { from: edge - span, to: edge };
        turn++;
        window.clearTimeout(timer);
        plot();
        keep();
        window.clearTimeout(soon);
        soon = window.setTimeout(() => void load(), 150);
    };
    const zoom = (factor, at) => {
        const end = shown.to;
        if (at === undefined)
            return move(span * factor, to === undefined ? undefined : end - (span * (1 - factor)) / 2);
        const length = Math.min(Math.max(span * factor, 10_000), 366 * DAY);
        move(length, at + ((end - at) * length) / span);
    };
    const pan = (part) => move(span, shown.to + part * span);
    const movable = (chart) => {
        const { element } = chart;
        element.classList.add("movable");
        element.addEventListener("wheel", (event) => {
            // with the ctrl key, so that the page can be scrolled over a chart
            if (!event.ctrlKey)
                return;
            event.preventDefault();
            zoom(event.deltaY > 0 ? 1.25 : 0.8, chart.timeAt(event.clientX));
        }, { passive: false });
        let held;
        element.addEventListener("pointerdown", (event) => {
            if (event.button !== 0)
                return;
            held = { at: chart.timeAt(event.clientX), to: shown.to, x: event.clientX };
            element.setPointerCapture(event.pointerId);
        });
        element.addEventListener("pointermove", (event) => {
            if (!held || Math.abs(event.clientX - held.x) < 3)
                return;
            const now = chart.timeAt(event.clientX) - shown.to + held.to;
            move(span, held.to + held.at - now);
        });
        const drop = () => (held = undefined);
        element.addEventListener("pointerup", (event) => {
            if (held && Math.abs(event.clientX - held.x) < 3)
                choose(chart.timeAt(event.clientX));
            drop();
        });
        element.addEventListener("keydown", (event) => {
            const at = chart.chosen();
            if (event.key !== "Enter" || at === undefined)
                return;
            choose(at);
            if (!then.hidden)
                then.focus();
        });
        element.addEventListener("pointercancel", drop);
    };
    const take = (id) => {
        const tag = plant.tags.find((x) => x.id === id);
        if (!tag)
            return;
        pick.value = "";
        choices.hidden = true;
        if (tags.includes(tag))
            return;
        if (tags.length === MOST) {
            note.textContent = t("tooMany");
            return;
        }
        tags = [...tags, tag];
        keep();
        void load();
    };
    const add = () => take(pick.value.trim());
    pick.addEventListener("change", add);
    // WebKit keeps the key for itself while it shows suggestions
    pick.addEventListener("keydown", (event) => event.key === "Enter" && add());
    spans.addEventListener("change", () => move(Number(spans.value), to));
    live.addEventListener("click", () => move(span, undefined));
    csv.addEventListener("click", () => {
        // what is shown: one line for each slot
        const lines = tags.flatMap((tag) => (data.get(tag.id) ?? []).map((s) => [tag.id, new Date(s.time).toISOString(), s.last ?? "", s.low ?? "", s.high ?? "", tag.unit ?? ""].join(",")));
        const file = new Blob([["tag,time,last,low,high,unit", ...lines, ""].join("\n")], { type: "text/csv" });
        const address = URL.createObjectURL(file);
        h("a", { href: address, download: "trend.csv" }).click();
        window.setTimeout(() => URL.revokeObjectURL(address), 10_000);
    });
    let width = 0;
    const sized = new ResizeObserver(() => {
        if (plots.clientWidth === width)
            return;
        width = plots.clientWidth;
        // not here: a chart that changes the size again would make the browser complain of a loop
        requestAnimationFrame(plot);
    });
    sized.observe(plots);
    const controls = h("div", { class: "who" }, pick, names, spans, button("←", t("earlier"), () => pan(-0.5)), button("→", t("later"), () => pan(0.5)), button("+", t("closer"), () => zoom(0.5)), button("−", t("wider"), () => zoom(2)), live, csv, then);
    keep();
    void load();
    return {
        element: h("div", { class: "page wide" }, controls, note, choices, plots, table),
        close() {
            open = false;
            window.clearTimeout(timer);
            window.clearTimeout(soon);
            sized.disconnect();
        },
    };
}
