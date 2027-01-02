// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// A screen as it was at a moment that is over, and how it went on from there. The server replays what it has
// recorded; this page shows it in a frame of its own, and nothing can be acknowledged or commanded in it.
import { PRIORITIES, getJson, getText, isOn } from "./api.js";
import { byNeed } from "./alarms.js";
import { moments } from "./chart.js";
import { h } from "./dom.js";
import { mark } from "./mark.js";
import { toPast, toScreen } from "./route.js";
import { screenView } from "./screen.js";
import { t, time, told } from "./text.js";
import { screenOf } from "./tree.js";
import { spanText } from "./trend.js";
const SECOND = 1000;
const HOUR = 3600 * SECOND;
/** One step back or on: so often everything is recorded. */
const STEP = 10 * SECOND;
/** What is so close to now may not be recorded yet. */
const PRESENT = 5 * SECOND;
const SPEEDS = [1, 10, 60, 600, 3600];
const SPANS = [HOUR / 6, HOUR, 8 * HOUR, 24 * HOUR];
/** So often the trends of a time that goes on are drawn again. */
const REDRAW = 5 * SECOND;
/** Alarms that are named beside the time; the others are counted. */
const NAMED = 3;
/** As many as the server tells at once. */
const MOST = 5000;
/** Whether the trends that end at the moment have to be drawn again. */
export function trendDue(then) {
    let [leap, at, drawn] = [-1, 0, 0];
    return () => {
        const due = leap !== then.leaps() || (at !== then.at() && Date.now() - drawn > REDRAW);
        if (due)
            [leap, at, drawn] = [then.leaps(), then.at(), Date.now()];
        return due;
    };
}
/** What goes on when somebody changes to another screen. */
const going = { at: 0, playing: false, speed: 10, span: HOUR };
/** A moment for a field that takes date and time on the clock of this computer. */
function forField(at) {
    return new Date(at - new Date(at).getTimezoneOffset() * 60_000).toISOString().slice(0, 19);
}
/** `standing` hears the alarms that stood, for the tree. */
export async function pastView(plant, screen, place, standing) {
    const values = new Map();
    /** Where the reader wants to be, and the moment that is shown. */
    let wanted = Math.min(place.at ?? (going.at || Date.now() - HOUR), Date.now() - PRESENT);
    let shown;
    let leaps = 0;
    let leaping = false;
    /** Whether somebody was looking then. */
    let seen = true;
    // on to another screen without a pause; a time in the address is looked at first
    let playing = place.at === undefined && going.playing;
    let [marked, opened] = [place.mark, place.open];
    const now = () => shown ?? wanted;
    let waiting = [];
    const news = () => {
        for (const go of waiting)
            go();
        waiting = [];
    };
    const next = () => new Promise((done) => {
        waiting.push(done);
        window.setTimeout(done, 250);
    });
    const drawing = await screenView(plant, screen, { at: now, leaps: () => leaps, values, next });
    const stage = drawing.element;
    const button = (label, click, ...inside) => h("button", { type: "button", title: label, "aria-label": label, click }, ...inside);
    const clock = h("time", { class: "moment" });
    const note = h("p", { class: "seen", role: "status" });
    const alarmsThen = h("p", { class: "alarms-then" });
    const back = h("a", { class: "button back" }, t("backToNow"));
    const head = h("header", { class: "then-head" }, h("strong", {}, t("past")), clock, note, alarmsThen, back);
    const play = h("button", { type: "button", class: "play" });
    const speed = h("select", { "aria-label": t("speed"), title: t("speed") }, ...SPEEDS.map((n) => h("option", { value: String(n), selected: n === going.speed }, `${n}×`)));
    const spans = h("select", { "aria-label": t("lineOfTime"), title: t("lineOfTime") }, ...SPANS.map((n) => h("option", { value: String(n), selected: n === going.span }, spanText(n))));
    const field = h("input", { type: "datetime-local", step: "1", "aria-label": t("dateAndTime"), required: true });
    const go = h("form", { class: "go-to" }, field, h("button", {}, t("goTo")));
    const thumb = h("span", { class: "thumb" });
    const marks = h("div", { class: "marks" });
    const scale = h("div", { class: "scale", "aria-hidden": "true" });
    const track = h("div", { class: "track", tabindex: "0", role: "slider", "aria-label": t("lineOfTime") }, marks, thumb);
    const lanes = h("div", { class: "lanes", "aria-hidden": "true" }, ...PRIORITIES.map((p) => h("span", { class: `some ${p}` }, mark(p, true))));
    const line = h("div", { class: "line" }, lanes, track, scale);
    const controls = h("div", { class: "controls" }, button(t("alarmBefore"), () => void toAlarm(-1), "⏮\uFE0E"), button(t("stepBack"), () => seek(wanted - STEP), "−10 s"), play, button(t("stepOn"), () => seek(wanted + STEP), "+10 s"), button(t("alarmAfter"), () => void toAlarm(1), "⏭\uFE0E"), speed, spans, go);
    const element = h("div", { class: "then" }, head, stage, h("div", { class: "then-bar" }, line, controls));
    let open = true;
    let source;
    let alarms = [];
    let soon = 0;
    // ---- the line of time
    let from = 0;
    let entries = [];
    /** The stretch whose alarms are known or asked for. */
    let asked = "";
    const to = () => from + going.span;
    const percent = (at) => `${(Math.min(Math.max((at - from) / going.span, 0), 1) * 100).toFixed(2)}%`;
    const drawMarks = () => {
        const known = new Map(plant.alarms.map((a) => [a.id, a]));
        const bars = [];
        const add = (id, begin, end) => {
            const alarm = known.get(id);
            if (!alarm)
                return;
            const bar = h("span", { class: alarm.priority, title: `${alarm.text}, ${time(begin)}` });
            bar.style.left = percent(begin);
            bar.style.right = `calc(100% - ${percent(end)})`;
            bar.style.top = `${PRIORITIES.indexOf(alarm.priority) * 25}%`;
            bars.push(bar);
        };
        const on = new Map();
        const told = new Set();
        for (const { time, subject, change } of entries) {
            if (change !== "raised" && change !== "returned")
                continue;
            if (change === "raised" && !on.has(subject))
                on.set(subject, time);
            if (change === "returned") {
                // without its beginning it was there before
                if (on.has(subject) || !told.has(subject))
                    add(subject, on.get(subject) ?? from, time);
                on.delete(subject);
            }
            told.add(subject);
        }
        const end = Math.min(to(), Date.now());
        for (const [id, begin] of on)
            add(id, begin, end);
        for (const alarm of alarms)
            if (isOn(alarm) && !told.has(alarm.id) && alarm.since < from)
                add(alarm.id, from, end);
        marks.replaceChildren(...bars);
        scale.replaceChildren(...moments(from + going.span * 0.04, to() - going.span * 0.04, Math.max(2, (track.clientWidth || 600) / 90)).map(({ at, label }) => {
            const text = h("span", {}, label);
            text.style.left = percent(at);
            return text;
        }));
    };
    const journal = async (begin, end) => (await getJson(`/api/journal?from=${Math.round(begin)}&to=${Math.round(end)}&most=${MOST}`)).entries;
    /** Keeps the moment in the window, and asks for the alarms of a new one. */
    const drawLine = async () => {
        const at = now();
        if (asked === "" || at < from || at > from + going.span * 0.98) {
            // a whole window begins at a round time, so that the labels stand still
            from = Math.floor((at - going.span * (playing ? 0.1 : 0.5)) / (going.span / 60)) * (going.span / 60);
        }
        thumb.style.left = percent(wanted);
        track.setAttribute("aria-valuemin", String(from));
        track.setAttribute("aria-valuemax", String(to()));
        track.setAttribute("aria-valuenow", String(Math.round(at)));
        track.setAttribute("aria-valuetext", time(at));
        const window = `${from} ${going.span}`;
        if (asked === window)
            return;
        asked = window;
        entries = [];
        drawMarks();
        try {
            const found = await journal(from, to());
            if (!open || asked !== window)
                return;
            entries = found;
            drawMarks();
        }
        catch {
            // the next window asks again
            if (asked === window)
                asked = "failed";
        }
    };
    /** To the next alarm that came, or the one before. */
    const toAlarm = async (way) => {
        const at = now();
        pause();
        try {
            // a busy day is a large file: no more is read than needed
            for (let length = HOUR; length < 10 * 24 * HOUR; length *= 6) {
                const found = await journal(way > 0 ? at + 1 : at - length, way > 0 ? at + length : at - 1);
                const came = found.filter((e) => e.change === "raised");
                const next = way > 0 ? came[0] : came.at(-1);
                if (!open)
                    return;
                if (next)
                    return seek(next.time);
                if (way > 0 && at + length > Date.now())
                    break;
            }
            note.textContent = t(way > 0 ? "noAlarmAfter" : "noAlarmBefore");
        }
        catch (error) {
            note.textContent = `${t("failed")} ${String(error)}`;
        }
    };
    // ---- what is shown
    let writing = 0;
    const keep = () => {
        window.clearTimeout(writing);
        // a browser refuses more than some hundred changes in a short time
        writing = window.setTimeout(() => {
            if (open)
                history.replaceState(null, "", toPast(screen.id, { at: wanted, mark: marked, open: opened }));
        }, 400);
    };
    const drawPlay = () => {
        const label = playing ? t("halt") : t("play");
        play.replaceChildren(playing ? "⏸\uFE0E" : "▶\uFE0E", ` ${label}`);
        going.playing = playing;
        // nothing moves while the time stands
        const host = stage.querySelector(".screen");
        if (!host)
            return;
        host.toggleAttribute("data-still", !playing);
        host.dataset["motion"] = playing ? (document.documentElement.dataset["motion"] ?? "off") : "off";
    };
    const drawBack = () => {
        back.href = toScreen(screen.id, marked, opened);
    };
    const drawAlarms = () => {
        const on = alarms.filter(isOn).sort(byNeed);
        const some = on.slice(0, NAMED).map((a) => h("a", { class: `some ${a.priority}`, href: toPast(screenOf(plant, a.tag) ?? screen.id, { mark: a.tag }) }, mark(a.priority, true), a.text));
        alarmsThen.replaceChildren(...(on.length > 0 ? some : seen ? [t("noAlarmOn")] : []), on.length > NAMED ? ` +${on.length - NAMED}` : "");
        standing(alarms);
        drawing.alarms(alarms);
    };
    const pause = () => {
        window.clearTimeout(soon);
        if (!playing)
            return;
        playing = false;
        source?.close();
        source = undefined;
        wanted = now();
        drawPlay();
        keep();
    };
    /** Nothing of another moment may stand there when the one that is wanted cannot be shown. */
    const nothing = (text, ...more) => {
        stage.classList.add("unknown");
        clock.textContent = time(wanted);
        shown = undefined;
        alarms = [];
        values.clear();
        drawAlarms();
        alarmsThen.replaceChildren();
        note.replaceChildren(text, ...more);
        element.removeAttribute("aria-busy");
    };
    const why = async () => {
        const mine = source;
        const of = encodeURIComponent(plant.tags[0]?.id ?? "");
        try {
            await getText(`/api/past?at=${Math.round(wanted)}&of=${of}`);
            if (open && source === mine)
                nothing(t("noConnection"));
        }
        catch (error) {
            if (!open || source !== mine)
                return;
            if (!String(error).includes(": 400 "))
                return nothing(`${t("failed")} ${String(error)}`);
            nothing(t("nothingThen"));
            try {
                const { begin } = await getJson(`/api/past?at=${Date.now() - PRESENT}&of=${of}`);
                if (!open || source !== mine || begin === undefined)
                    return;
                nothing(`${t("nothingThen")} `, h("button", { type: "button", click: () => seek(begin) }, `${t("recordBegins")} ${time(begin)}`));
            }
            catch {
                // then there is no record at all
            }
        }
    };
    /** Asks for the moment that is wanted, and when it plays for all that follows. */
    const ask = () => {
        window.clearTimeout(soon);
        source?.close();
        element.setAttribute("aria-busy", "true");
        const tags = plant.tags.filter((x) => screen.cards.includes(x.id) || (opened !== undefined && (x.owner === opened || x.id === opened)));
        const of = tags.length === 0 ? "&values=0" : `&of=${tags.map((x) => encodeURIComponent(x.id)).join(",")}`;
        const address = `/api/replay?from=${Math.round(wanted)}&speed=${going.speed}&screen=${encodeURIComponent(screen.id)}${of}`;
        const mine = new EventSource(told(address));
        source = mine;
        let heard = 0;
        const on = (name, act) => mine.addEventListener(name, (event) => {
            if (open && source === mine)
                act(event.data);
        });
        on("moment", (data) => {
            // a picture is complete when the next one begins
            if (heard++ > 0 && !playing)
                return mine.close();
            const moment = JSON.parse(data);
            shown = moment.at;
            if (leaping)
                leaps++;
            leaping = false;
            if (playing)
                wanted = moment.at;
            going.at = moment.at;
            clock.textContent = time(moment.at);
            clock.dateTime = new Date(moment.at).toISOString();
            const text = moment.seen ? "" : `${t("nobodyLooked")} ${time(moment.last)}`;
            if (note.textContent !== text)
                note.textContent = text;
            element.classList.toggle("unseen", !moment.seen);
            if (seen !== moment.seen) {
                seen = moment.seen;
                drawAlarms();
            }
            if (document.activeElement !== field)
                field.value = forField(moment.at);
            void drawLine();
            if (playing && heard % 5 === 0)
                keep();
        });
        on("alarms", (data) => {
            ({ alarms } = JSON.parse(data));
            drawAlarms();
            drawMarks();
        });
        on("values", (data) => {
            for (const value of JSON.parse(data).values) {
                // what was known before nobody looked is not what was
                values.set(value.tag, value.quality === "none" ? { ...value, value: null } : value);
            }
            news();
        });
        on("draw", (data) => {
            drawing.draw(JSON.parse(data).parts);
            stage.classList.remove("unknown");
            element.removeAttribute("aria-busy");
            if (!playing)
                mine.close();
        });
        on("end", () => {
            mine.close();
            if (!playing)
                return;
            pause();
            note.textContent = t("presentReached");
        });
        // the page hears of another plant by itself, and begins anew
        on("plant", () => mine.close());
        // the browser would begin again at the first moment
        mine.addEventListener("error", () => {
            if (!open || source !== mine)
                return;
            mine.close();
            if (heard === 0) {
                playing = false;
                drawPlay();
                void why();
            }
            else {
                pause();
                note.textContent = t("noConnection");
            }
        });
    };
    const seek = (at) => {
        if (!Number.isFinite(at))
            return;
        wanted = Math.round(Math.min(Math.max(at, 0), Date.now() - PRESENT));
        leaping = true;
        thumb.style.left = percent(wanted);
        window.clearTimeout(soon);
        // when the hand rests
        soon = window.setTimeout(ask, 150);
        keep();
    };
    const toggle = () => {
        if (playing)
            return pause();
        playing = true;
        drawPlay();
        ask();
    };
    play.addEventListener("click", toggle);
    speed.addEventListener("change", () => {
        going.speed = Number(speed.value);
        if (playing)
            ask();
    });
    spans.addEventListener("change", () => {
        going.span = Number(spans.value);
        asked = "";
        void drawLine();
    });
    go.addEventListener("submit", (event) => {
        event.preventDefault();
        const at = new Date(field.value).getTime();
        field.blur();
        seek(at);
    });
    const timeAt = (event) => {
        const box = track.getBoundingClientRect();
        return from + Math.min(Math.max((event.clientX - box.left) / box.width, 0), 1) * going.span;
    };
    track.addEventListener("pointerdown", (event) => {
        if (event.button !== 0)
            return;
        track.setPointerCapture(event.pointerId);
        seek(timeAt(event));
    });
    track.addEventListener("pointermove", (event) => track.hasPointerCapture(event.pointerId) && seek(timeAt(event)));
    track.addEventListener("keydown", (event) => {
        if (event.ctrlKey || event.altKey || event.metaKey)
            return;
        const step = { ArrowLeft: -STEP, ArrowDown: -STEP, ArrowRight: STEP, ArrowUp: STEP, PageDown: -going.span / 10, PageUp: going.span / 10 }[event.key];
        if (step !== undefined)
            seek(wanted + step);
        else if (event.key === "Home")
            seek(from);
        else if (event.key === "End")
            seek(to() - 1);
        else if (event.key === " ")
            toggle();
        else
            return;
        event.preventDefault();
    });
    let width = 0;
    const sized = new ResizeObserver(() => {
        if (track.clientWidth === width)
            return;
        width = track.clientWidth;
        requestAnimationFrame(drawMarks);
    });
    sized.observe(track);
    // the drawing came with the values of now: it is not seen before it shows then
    stage.classList.add("unknown");
    clock.textContent = time(wanted);
    drawing.at(marked, opened);
    drawBack();
    drawPlay();
    void drawLine();
    ask();
    keep();
    return {
        element,
        at(mark, next, at) {
            const other = next !== opened;
            [marked, opened] = [mark, next];
            drawing.at(mark, next);
            drawBack();
            keep();
            if (at !== undefined && at !== wanted)
                return seek(at);
            // the values of what was opened now are needed too
            if (other && next !== undefined) {
                wanted = now();
                ask();
            }
        },
        close() {
            open = false;
            source?.close();
            window.clearTimeout(soon);
            window.clearTimeout(writing);
            sized.disconnect();
            drawing.close();
        },
    };
}
