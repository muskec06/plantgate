// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The commands of one equipment: chosen, confirmed within a time, and looked after. Everything is
// decided by the commander, a program of its own; this only shows what it says.
import { getJson, sendJson } from "./api.js";
import { h } from "./dom.js";
import { signedIn } from "./session.js";
import { t, telling } from "./text.js";
/** The words of the language, D-070. */
export const ORDERS = { start: "start", stop: "stop", open: "open", close: "close", reset: "reset" };
/** What the commander gave for the password. It is kept for as long as this page is open. */
let secret;
async function ask(act, more = {}) {
    return sendJson(`/api/command/${act}`, { lang: telling(), secret: secret ?? "", ...more });
}
/** Whoever signs out does not command any more either. */
export async function layDown() {
    if (secret === undefined)
        return;
    const old = secret;
    secret = undefined;
    try {
        await ask("leave", { secret: old });
    }
    catch {
        // it ends by itself after a while
    }
}
/** Answers that need no more than a sentence. */
const SENTENCES = {
    absent: "commanderAbsent",
    unsure: "commandUnsure",
    other: "commandOther",
    taken: "commandTaken",
    unselected: "commandLate",
    late: "commandLate",
    refused: "commandRefused",
    held: "commandHeld",
    dropped: "commandDropped",
    waiting: "commandWaiting",
    done: "commandDone",
    same: "commandSame",
    failed: "commandFailed",
    unseen: "commandUnseen",
};
const pause = (time) => new Promise((done) => window.setTimeout(done, time));
/** What holds back, as sentences. */
function reasons(said) {
    return said.flatMap(({ fields: [kind, why, needs, now, holds] }) => kind === "condition" && holds === "no" ? [`${why}: ${t("needs")} ${needs}, ${t("nowIs")} ${now}`] : []);
}
export function commandPanel(plant, id) {
    const orders = plant.commands.filter((c) => c.equipment === id).flatMap((c) => ORDERS[c.command] ?? []);
    if (orders.length === 0 || signedIn() === undefined)
        return undefined;
    const short = id.slice(id.lastIndexOf("/") + 1);
    const title = h("h3", { id: "commands", tabindex: "-1" }, t("commands"));
    const place = h("div");
    const said = h("p", { role: "status", class: "said" });
    const element = h("section", { class: "commands", "aria-labelledby": "commands", hidden: true }, title, place, said);
    let open = true;
    /** Counts what is shown, so that a late answer does not change something newer. */
    let turn = 0;
    let chosen;
    let sentence = "";
    const say = (text) => {
        // the same again is not read out again
        if (text !== sentence)
            said.textContent = text;
        sentence = text;
    };
    const tell = (answer) => {
        const key = SENTENCES[answer.answer];
        const why = answer.answer === "held" ? ` ${reasons(answer.lines).join("; ")}` : answer.answer === "unsent" || answer.answer === "trouble" ? ` ${answer.lines[0]?.fields[0] ?? ""}` : "";
        say(`${t(key ?? "commandUnsent")}${why}`);
    };
    const put = (...parts) => {
        turn++;
        place.replaceChildren(...parts);
    };
    const askPassword = (why) => {
        secret = undefined;
        const password = h("input", { type: "password", autocomplete: "current-password", required: true, id: "command-password" });
        const go = h("button", { type: "submit" }, t("commandEnter"));
        const form = h("form", {}, h("label", { for: "command-password" }, t("commandPassword")), h("div", { class: "who" }, password, go));
        form.addEventListener("submit", (event) => {
            event.preventDefault();
            go.disabled = true;
            void ask("enter", { secret: password.value })
                .then((answer) => {
                password.value = "";
                const token = answer.lines[0]?.fields[0];
                if (answer.answer === "entered" && token !== undefined) {
                    secret = token;
                    // closed or signed out meanwhile
                    if (!open)
                        return void layDown();
                    say("");
                    showOrders();
                    title.focus();
                }
                else if (answer.answer === "wait")
                    say(`${t("tooOften")} (${token} s)`);
                else if (answer.answer === "wrong")
                    say(t("wrongPassword"));
                else
                    tell(answer);
            })
                .catch(() => say(t("commandNotAsked")))
                .finally(() => (go.disabled = false));
        });
        put(form);
        if (why)
            say(t(why));
    };
    /** Something that every step can come to; true when it was that. */
    const ended = (answer) => {
        if (answer.answer !== "over")
            return false;
        chosen = undefined;
        askPassword("commandOver");
        return true;
    };
    let buttons = [];
    const showOrders = () => {
        chosen = undefined;
        buttons = orders.map((order, i) => {
            const why = h("span", { id: `why-${i}`, class: "source" });
            const button = h("button", { type: "button", disabled: true, "aria-describedby": `why-${i}`, click: () => void select(order) }, t(order));
            return { order, button, why };
        });
        put(h("ul", { class: "plain orders" }, ...buttons.map((b) => h("li", {}, b.button, b.why))));
        void look();
    };
    const look = async () => {
        const mine = turn;
        let answer;
        try {
            answer = await ask("look", { equipment: id });
        }
        catch {
            answer = { answer: "unsure", lines: [] };
        }
        if (!open || mine !== turn || ended(answer))
            return;
        const good = answer.answer === "commands";
        for (const { order, button, why } of buttons) {
            const from = answer.lines.findIndex(({ fields }) => fields[0] === "command" && fields[1] === order);
            const rest = answer.lines.slice(from + 1);
            const end = rest.findIndex(({ fields }) => fields[0] === "command");
            const held = from < 0 ? [] : reasons(end < 0 ? rest : rest.slice(0, end));
            const text = held.join("; ");
            if (why.textContent !== text)
                why.textContent = text;
            button.disabled = !good || from < 0 || held.length > 0;
        }
        if (!good)
            tell(answer);
        else if ([t("commandUnsure"), t("commanderAbsent"), t("commandOther")].includes(sentence))
            say("");
    };
    const select = async (order) => {
        put(h("p", {}, t("commandAsking")));
        say("");
        const mine = turn;
        let answer;
        try {
            answer = await ask("select", { equipment: id, command: order });
        }
        catch {
            answer = { answer: "unsent", lines: [] };
        }
        if (mine !== turn)
            return;
        if (!open) {
            if (answer.answer === "selected")
                void ask("drop", { equipment: id, command: order }).catch(() => undefined);
            return;
        }
        if (ended(answer))
            return;
        if (answer.answer !== "selected") {
            showOrders();
            tell(answer);
            title.focus();
            return;
        }
        chosen = order;
        const until = Date.now() + 1000 * Number(answer.lines.find(({ fields }) => fields[0] === "seconds")?.fields[1] ?? 0);
        const question = h("p", { tabindex: "-1", id: "question", class: "question" }, `${short}: ${t(order)}?`);
        const left = h("span", { class: "source", "aria-hidden": "true" });
        const yes = h("button", { type: "button", class: "yes", click: () => void confirm(order) }, `${t("commandYes")}: ${t(order)}`);
        const no = h("button", { type: "button", click: () => void giveUp() }, t("commandNo"));
        // these hold, so the reason why they would not is no news
        const conditions = answer.lines.flatMap(({ fields: [kind, , needs, now] }) => (kind === "condition" ? [h("li", {}, `✓ ${needs}, ${t("nowIs")} ${now}`)] : []));
        put(h("div", { role: "group", "aria-labelledby": "question" }, question, h("ul", { class: "plain source" }, ...conditions), h("div", { class: "who" }, yes, no, left)));
        // not on the button: a second Enter must not confirm what nobody has read
        question.focus();
        const shown = turn;
        while (open && turn === shown) {
            const seconds = Math.ceil((until - Date.now()) / 1000);
            if (seconds <= 0) {
                showOrders();
                say(t("commandLate"));
                title.focus();
                return;
            }
            left.textContent = `${seconds} s`;
            await pause(250);
        }
    };
    const giveUp = () => {
        if (chosen === undefined)
            return false;
        const order = chosen;
        chosen = undefined;
        // it ends by itself when this does not arrive
        void ask("drop", { equipment: id, command: order }).catch(() => undefined);
        if (open) {
            showOrders();
            say(t("commandDropped"));
            title.focus();
        }
        return true;
    };
    const confirm = async (order) => {
        chosen = undefined;
        put(h("p", {}, `${short}: ${t(order)}`));
        title.focus();
        say(t("commandWaiting"));
        let answer;
        try {
            answer = await ask("confirm", { equipment: id, command: order });
            const end = Date.now() + 40_000;
            while (answer.answer === "sent" || answer.answer === "waiting") {
                if (!open)
                    return;
                if (Date.now() > end)
                    answer = { answer: "unsure", lines: [] };
                else {
                    await pause(400);
                    answer = await ask("result", { equipment: id });
                }
            }
        }
        catch {
            answer = { answer: "unsure", lines: [] };
        }
        if (!open || ended(answer))
            return;
        showOrders();
        tell(answer);
    };
    void (async () => {
        let known = false;
        while (open) {
            try {
                if (!known) {
                    const { answer } = await getJson("/api/command");
                    if (!open)
                        return;
                    if (answer === "no")
                        return;
                    element.hidden = false;
                    if (answer === "yes") {
                        known = true;
                        say("");
                        if (secret === undefined)
                            askPassword();
                        else
                            showOrders();
                    }
                    else
                        tell({ answer, lines: [] });
                }
                else if (secret !== undefined && chosen === undefined && place.querySelector(".orders"))
                    await look();
            }
            catch {
                // the bar says that the connection is lost
            }
            await pause(2000);
        }
    })();
    return {
        element,
        giveUp,
        close() {
            open = false;
            giveUp();
        },
    };
}
