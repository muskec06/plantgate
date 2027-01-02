// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The page: a bar, the units, and one view. The view is in the address, #/screen/HPU.
import { alarmView } from "./alarms.js";
import { PRIORITIES, getJson, isOn } from "./api.js";
import { layDown } from "./command.js";
import { commandLog } from "./commandlog.js";
import { h } from "./dom.js";
import { energyView } from "./energy.js";
import { journalView } from "./journal.js";
import { Link } from "./link.js";
import { countDue, maintenanceView } from "./maintenance.js";
import { mark } from "./mark.js";
import { pastView } from "./past.js";
import { reportView } from "./reports.js";
import { revisionView } from "./revisions.js";
import { route } from "./route.js";
import { screenView } from "./screen.js";
import { mayEnter, signInForm, signOut, signedIn } from "./session.js";
import { THEMES, applyMotion, applyOld, applyTheme, language, motion, remember, theme } from "./settings.js";
import { LANGUAGES, setLanguage, t, told } from "./text.js";
import { tree } from "./tree.js";
import { trendView } from "./trend.js";
let plant;
let alarms = [];
/** The number of the last event in `alarms`. */
let event = 0;
let connected = false;
/** Counts the views, so that a slow answer does not replace a newer one. */
let turn = 0;
/** The screen in the view. */
let shownScreen;
let shown;
/** Whether the view shows what is over, and the alarms that stood then. */
let past = false;
let alarmsThen = [];
const skip = h("a", { class: "skip", href: "#view" });
const bar = h("header", { class: "bar" });
const nav = h("nav", { class: "tree" });
const view = h("main", { class: "view", id: "view", tabindex: "-1" });
skip.addEventListener("click", (event) => {
    // the fragment belongs to the views
    event.preventDefault();
    view.focus();
});
/** The screen in the address. */
function here() {
    const at = route();
    return at.view === "screen" || at.view === "past" ? (at.id ?? plant?.screens[0]?.id ?? "") : "";
}
function choice(label, now, options, pick) {
    const all = options.map(([value, text]) => h("option", { value, selected: value === now }, text));
    const change = (event) => pick(event.target.value);
    return h("select", { "aria-label": label, title: label, change }, ...all);
}
const connection = h("div", { role: "status" });
const counts = h("a", { class: "counts", href: "#/alarms" });
/** The parts of the bar that change; the menus beside them stay as they are. */
function drawState() {
    const items = PRIORITIES.map((priority) => {
        const n = alarms.filter((a) => isOn(a) && a.priority === priority).length;
        return h("span", { class: `count ${priority}${n > 0 ? " some" : ""}` }, mark(priority, n > 0), `${n} ${t(priority)}`);
    });
    counts.setAttribute("title", t("alarms"));
    // above the frame of the past stands what is now
    counts.replaceChildren(...(past ? [h("strong", {}, t("nowAre"))] : []), ...items);
    const state = connected ? h("span", { class: "link" }, t("connected")) : h("span", { class: "link lost" }, t("noConnection"));
    if (connection.textContent !== state.textContent)
        connection.replaceChildren(state);
}
/** How many services are due; they are no alarms and do not stand among them. */
const dueNow = h("span", { class: "due-now" });
let askedDue = 0;
async function drawDue() {
    askedDue = Date.now();
    let due = 0;
    try {
        if (plant?.services)
            due = await countDue();
    }
    catch {
        // the link says it when the server is gone
        return;
    }
    dueNow.textContent = due > 0 ? `${due} ${t("areDue")}` : "";
}
/** Marks the view that is open. */
function drawPlace() {
    const { view } = route();
    for (const link of bar.querySelectorAll("a.go")) {
        if (link.getAttribute("href") === `#/${view === "shelved" ? "alarms" : view === "commands" ? "journal" : view}`)
            link.setAttribute("aria-current", "page");
        else
            link.removeAttribute("aria-current");
    }
}
function drawBar() {
    drawState();
    const name = signedIn();
    const person = name === undefined ? [] : [h("span", {}, name), h("button", { type: "button", click: () => void leave() }, t("signOut"))];
    // no "0 alarms" where nothing is known
    const links = () => ["alarms", "journal", "trend", ...(plant?.history ? ["past"] : []), ...(plant?.energy ? ["energy"] : []), ...(plant?.services ? ["maintenance"] : []), ...(plant?.reports ? ["reports"] : [])].map((view) => h("a", { class: "go", href: `#/${view}` }, t(view), view === "maintenance" ? dueNow : null));
    const known = plant ? [connection, counts, ...links()] : [];
    bar.replaceChildren(h("h1", {}, plant?.label || "stationowl"), ...(plant && plant.revision > 0 ? [h("a", { class: "revision", href: "#/revisions" }, `${t("revision")} ${plant.revision}`)] : []), ...known, h("span", { class: "space" }), ...person, choice(t("language"), language(), Object.entries(LANGUAGES), (value) => {
        remember("language", value);
        setLanguage(language());
        // the texts of the plant come in the new language too
        void start().then(readAlarms);
    }), choice(t("theme"), theme(), THEMES.map((name) => [name, t(name)]), (value) => {
        remember("theme", value);
        applyTheme();
    }), 
    // where it is off by the system, it can still be wanted here
    choice(t("motion"), motion() ? "on" : "off", [["on", t("moves")], ["off", t("still")]], (value) => {
        remember("motion", value);
        applyMotion();
    }), ...(plant?.simulated ? [h("p", { class: "simulated" }, t("simulated"))] : []));
    drawPlace();
}
function drawTree() {
    nav.setAttribute("aria-label", t("units"));
    if (!plant)
        return;
    const next = tree(plant, past ? alarmsThen : alarms, here(), past);
    if (nav.innerHTML === next.outerHTML)
        return;
    // what is unfolded and focused stays so
    const open = [...nav.querySelectorAll("details[open]")].map((d) => d.getAttribute("data-id"));
    const focused = nav.contains(document.activeElement) ? document.activeElement?.getAttribute("href") : undefined;
    nav.replaceChildren(next);
    for (const fold of nav.querySelectorAll("details"))
        fold.open ||= open.includes(fold.getAttribute("data-id"));
    if (focused)
        nav.querySelector(`a[href="${CSS.escape(focused)}"]`)?.focus();
}
async function drawView() {
    if (!plant)
        return;
    const mine = ++turn;
    const at = route();
    const then = at.view === "past" && plant.history;
    const screen = at.view === "screen" || then ? plant.screens.find((s) => s.id === here()) : undefined;
    const title = at.view === "screen" ? screen?.title : then && screen ? `${t("past")}: ${screen.title}` : t(at.view);
    document.title = `${title ?? "stationowl"}${plant.label ? ` – ${plant.label}` : ""}`;
    let next;
    try {
        if (screen && at.view === "past") {
            next = await pastView(plant, screen, at, (stood) => {
                // the one before may still tell something while the next one comes
                alarmsThen = stood;
                if (past)
                    drawTree();
            });
        }
        else if (screen) {
            const drawing = await screenView(plant, screen);
            if (at.view === "screen")
                drawing.at(at.mark, at.open);
            next = drawing;
        }
        else if (at.view === "journal")
            next = journalView(plant);
        else if (at.view === "commands")
            next = commandLog(plant);
        else if (at.view === "revisions")
            next = revisionView();
        else if (at.view === "energy")
            next = energyView(at.what);
        else if (at.view === "maintenance")
            next = maintenanceView(plant, at.of);
        else if (at.view === "reports")
            next = reportView(plant, at.what);
        else if (at.view === "trend")
            next = trendView(plant, at.tags, at.span, at.to);
        else if (at.view === "screen" || then)
            next = { element: h("p", {}, t("missing")) };
        else if (at.view === "past")
            next = { element: h("p", {}, t("noHistory")) };
        else
            next = alarmView(plant, at.view === "shelved");
    }
    catch (error) {
        next = { element: h("p", { role: "alert" }, `${t("failed")} ${String(error)}`) };
    }
    if (mine !== turn) {
        next.close?.();
        return;
    }
    shown?.close?.();
    shown = next;
    shownScreen = screen?.id;
    view.replaceChildren(next.element);
    // the frame comes and goes together with what it is around
    past = then && screen !== undefined;
    document.body.classList.toggle("replay", past);
    drawState();
    drawTree();
    next.alarms?.(alarms, event);
    // the first message brings a screen up to date
    if ((screen && !past) || link.follows())
        link.open(next.draw && screen?.id);
}
function draw() {
    setLanguage(language());
    skip.textContent = t("skip");
    drawBar();
    drawTree();
    void drawView();
}
/** Signs out. The page is quiet first, so that nothing asks without a session. */
async function leave() {
    link.stop();
    shown?.close?.();
    for (let i = 0; asking && i < 20; i++)
        await new Promise((done) => window.setTimeout(done, 50));
    try {
        await layDown();
        await signOut();
    }
    catch {
        // whether it is over is asked next
    }
    await enter();
    if (outside)
        return;
    // it is not: the page goes on
    link.open(undefined);
    void drawView();
}
/** Asks again for the alarms; several changes at once become one question. */
let asking = false;
let again = false;
/** The last event after which the services were counted. */
let seenEvent = -1;
async function readAlarms() {
    if (asking) {
        again = true;
        return;
    }
    asking = true;
    do {
        again = false;
        try {
            ({ alarms, event } = await getJson(told("/api/alarms")));
            if (event !== seenEvent)
                void drawDue();
            seenEvent = event;
            drawState();
            drawTree();
            shown?.alarms?.(alarms, event);
        }
        catch {
            // the link notices and asks again when the server is back
        }
    } while (again);
    asking = false;
}
const link = new Link({
    state(now) {
        // the plant may be another one after a restart
        if (now && !connected)
            void start();
        // the session may be over
        if (!now)
            void enter();
        connected = now;
        applyMotion(now);
        applyOld(!now);
        view.classList.toggle("old", !now);
        drawState();
    },
    alarms: () => void readAlarms(),
    plant: () => void start().then(readAlarms),
    draw: (parts) => shown?.draw?.(parts),
});
/** Before the door: at the start, and until somebody has signed in. */
let outside = true;
/** Opens the page, or shows the door to it. */
async function enter() {
    let open;
    try {
        open = await mayEnter();
    }
    catch {
        // the server is gone; an open connection tries again by itself
        if (outside)
            window.setTimeout(() => void enter(), 2000);
        return;
    }
    if (open) {
        if (!outside)
            return;
        outside = false;
        drawBar();
        link.open(undefined);
        return;
    }
    link.stop();
    if (outside && shown === undefined && view.querySelector("form"))
        return;
    outside = true;
    connected = false;
    applyMotion(false);
    shown?.close?.();
    shown = undefined;
    shownScreen = undefined;
    past = false;
    document.body.classList.remove("replay");
    plant = undefined;
    alarms = [];
    turn++;
    nav.replaceChildren();
    view.classList.remove("old");
    view.replaceChildren(signInForm(() => void enter()));
    drawBar();
}
async function start() {
    try {
        plant = await getJson(told("/api/plant"));
        void drawDue();
        draw();
    }
    catch {
        // see above
    }
}
applyTheme();
setLanguage(language());
document.body.replaceChildren(skip, bar, nav, view);
view.append(h("p", {}, t("loading")));
drawBar();
addEventListener("hashchange", () => {
    drawPlace();
    const at = route();
    if ((at.view === "screen" || at.view === "past") && shownScreen !== undefined && here() === shownScreen && past === (at.view === "past")) {
        // a view that is on its way is no longer wanted
        turn++;
        shown?.at?.(at.mark, at.open, at.view === "past" ? at.at : undefined);
        return;
    }
    if (!past)
        drawTree();
    void drawView();
});
// a day ends, or a counter goes on, without any event
window.setInterval(() => {
    if (!outside && connected && Date.now() - askedDue > 300_000)
        void drawDue();
}, 60_000);
void enter();
