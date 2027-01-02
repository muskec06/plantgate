// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// Opens the page of every example in a browser, against the built-in simulator.
// Needs `cargo build` and `bash scripts/playground.sh` first, and Playwright with Chromium.
//   BROWSER=firefox node scripts/browser-test.js [folder for pictures]
//   ONLY=playground node scripts/browser-test.js, for those with this in their name
"use strict";
const { execFileSync, spawn } = require("node:child_process");
const { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } = require("node:fs");
const http = require("node:http");
const os = require("node:os");
const path = require("node:path");
const zlib = require("node:zlib");
const playwright = require("playwright");

const ROOT = path.join(__dirname, "..");
const PICTURES = process.argv[2];
/** chromium, firefox or webkit */
const BROWSER = process.env.BROWSER ?? "chromium";
const AT_ONCE = Math.max(4, os.cpus().length);
const BINARY = path.join(ROOT, "target/debug/stationowl");
const COMMANDER = path.join(ROOT, "target/debug/stationowl-command");

function must(condition, message) {
  if (!condition) throw new Error(message);
}

/** Starts `stationowl serve` and returns the process and its address. */
function serve(example, ...args) {
  const child = spawn(BINARY, ["serve", path.resolve(ROOT, "examples", example), "--simulate", ...(args.includes("--port") ? [] : ["--port", "0"]), ...args], { cwd: ROOT });
  return new Promise((resolve, reject) => {
    child.on("error", reject);
    child.on("exit", (code) => reject(new Error(`the server ended with ${code}`)));
    child.stderr.on("data", (text) => process.stderr.write(text));
    child.stdout.once("data", (text) => resolve({ child, base: String(text).split(" ")[0] }));
  });
}

/** A page that fails the test for everything it complains about. */
async function open(browser, base, options = {}) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, ...options });
  page.setDefaultTimeout(20_000);
  page.complaints = [];
  page.on("console", (m) => m.type() === "error" && page.complaints.push(`${m.text()} (${m.location().url}:${m.location().lineNumber})`));
  page.on("pageerror", (e) => page.complaints.push(`${e} ${e.stack}`));
  await page.goto(base);
  await page.waitForSelector(".screen, .page");
  return page;
}

async function picture(page, name) {
  if (PICTURES) await page.screenshot({ path: path.join(PICTURES, `${name}.png`) });
}

const tests = {};
for (const example of readdirSync(path.join(ROOT, "examples"))) {
  tests[`shell: ${example}`] = async (browser) => {
    const { child, base } = await serve(example);
    try {
      const page = await open(browser, base, { colorScheme: "dark", locale: "tr-TR" });
      await page.getByText("bağlı", { exact: true }).waitFor();
      must((await page.getAttribute("html", "data-theme")) === "dark", "not dark after the system");
      await picture(page, `${example}-dark-tr`);
      await page.getByLabel("Dil").selectOption("en");
      await page.getByText("connected", { exact: true }).waitFor();
      await page.getByLabel("Colours").selectOption("light");
      must((await page.getAttribute(".screen", "data-theme")) === "light", "the screen stays dark");
      const { screens } = await (await fetch(`${base}/api/plant`)).json();
      for (const screen of screens) {
        await page.goto(`${base}/#/screen/${screen.id}`);
        await page.waitForSelector(`.screen svg[data-screen="${screen.id}"]`);
        must((await page.title()).startsWith(screen.title), `wrong title for ${screen.id}`);
        must((await page.locator('.tree a[aria-current="page"]').count()) === 1, `${screen.id} is not marked in the tree`);
        await picture(page, `${example}-${screen.id.replaceAll("/", "-")}`);
      }
      // settings and address stay after a reload
      await page.reload();
      await page.waitForSelector(`.screen svg[data-screen="${screens.at(-1).id}"]`);
      must((await page.getAttribute("html", "lang")) === "en", "the language is forgotten");
      if (screens.length > 1) {
        await page.goBack();
        await page.waitForSelector(`.screen svg[data-screen="${screens.at(-2).id}"]`);
      }
      await page.goto(`${base}/#/screen/%zz`);
      await page.getByText("There is no such screen.").waitFor();
      must(page.complaints.length === 0, page.complaints.join("\n"));
    } finally {
      child.removeAllListeners("exit");
      child.kill();
    }
  };
}

/** The changing groups of the screen in the page, and of one that the server draws afresh. */
async function groups(page, base, id) {
  const fresh = await (await fetch(`${base}/screens/${id.replaceAll("/", "-")}.svg?style=0`)).text();
  return page.evaluate((text) => {
    // what the page adds for the keyboard is its own
    const own = / (tabindex|role|aria-label)="[^"]*"/g;
    const list = (root) => [...root.querySelectorAll("g[data-id]")].map((g) => g.outerHTML.replace(own, ""));
    const live = list(document.querySelector(".screen").shadowRoot);
    // nodes of one document, so that both are written in the same way
    const drawn = new DOMParser().parseFromString(text, "image/svg+xml").documentElement;
    return { live, fresh: list(document.importNode(drawn, true)) };
  }, fresh);
}

tests["live screen: the server goes and comes back, a pump fails"] = async (browser) => {
  const scenario = "examples/hydraulic-unit/pump-fault.scenario";
  let { child, base } = await serve("hydraulic-unit");
  try {
    const page = await open(browser, `${base}/#/screen/HPU`, { locale: "en-US" });
    await page.evaluate(() => (window.untouched = true));
    const field = page.locator('.screen g[data-id="HPU/RUN1"]');
    await field.getByText("running").waitFor();
    await page.locator('.screen g.symbol.on[data-id="HPU/P1"]').waitFor();

    child.removeAllListeners("exit");
    child.kill();
    await page.getByText("no connection").waitFor();
    must(await page.locator(".view.old").count(), "old values look like new ones");
    await picture(page, "live-lost");
    ({ child } = await serve("hydraulic-unit", "--port", new URL(base).port, "--scenario", scenario, "--speed", "30", "--period", "0.2"));
    await page.getByText("connected", { exact: true }).waitFor();
    // the fault comes after 300 s, 10 s here, and stays for 1000 s: a slow computer sees it too
    await field.getByText("fault").waitFor();
    await field.locator(".alarm.high").waitFor({ state: "attached" });
    await page.locator('.screen g.symbol.off[data-id="HPU/P1"]').waitFor();
    await page.locator(".count.high.some").waitFor();
    // the equipment itself is marked, with the shape of the priority
    await page.locator('.screen g.symbol.in-high[data-id="HPU/P1"] .sign.high').waitFor();
    must((await page.locator(".count .sign").evaluateAll((all) => new Set(all.map((x) => x.innerHTML)).size)) === 4, "two priorities look the same");
    await picture(page, "live-fault");
    // what has been patched together is what the server would draw now
    let same = false;
    for (let i = 0; i < 50 && !same; i++) {
      const { live, fresh } = await groups(page, base, "HPU");
      must(live.length === fresh.length && live.length > 20, `${live.length} and ${fresh.length} groups`);
      same = live.join("\n") === fresh.join("\n");
    }
    must(same, "the live screen is never what the server draws");

    must(await page.evaluate(() => window.untouched), "the page was loaded again");
    // that nobody answers is what this test is about; each browser says it differently
    const unexpected = page.complaints.filter((c) => !/ERR_|Connection refused|Connection reset|Could not connect|can’t establish|interrupted|NetworkError/.test(c));
    must(unexpected.length === 0, unexpected.join("\n"));
  } finally {
    child.removeAllListeners("exit");
    child.kill();
  }
};

tests["ways through the screens, zoom and pan"] = async (browser) => {
  const { child, base } = await serve("hydraulic-unit");
  try {
    const page = await open(browser, base);
    const box = () => page.evaluate(() => document.querySelector(".screen").shadowRoot.querySelector("svg").getAttribute("viewBox"));
    const at = (id) => page.waitForSelector(`.screen svg[data-screen="${id}"]`);
    // the value above a tile belongs to it
    await page.locator('.screen g[data-id="HPU/PT1"]').first().click();
    await at("HPU");
    // its text lies above the arrow, as for a real pointer
    await page.locator('.screen .end[data-id="TUR/SV1"]').first().click({ force: true });
    await at("TUR");
    await page.goBack();
    await at("HPU");
    await page.locator('.screen .end[data-id="TUR/SV1"]').first().press("Enter");
    await at("TUR");
    await page.goBack();
    await at("HPU");
    // everything is in the window
    const inside = await page.evaluate(() => {
      const host = document.querySelector(".screen");
      const [outer, all] = [host.getBoundingClientRect(), [...host.shadowRoot.querySelectorAll("g[data-id]")]];
      return all.every((g) => {
        const r = g.getBoundingClientRect();
        return r.left >= outer.left && r.right <= outer.right && r.top >= outer.top && r.bottom <= outer.bottom;
      });
    });
    must(inside, "the screen does not fit the window");
    // the size is taken over in the next frame
    await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
    const whole = await box();
    const middle = await page.locator(".screen").boundingBox();
    const [x, y] = [middle.x + middle.width / 2, middle.y + middle.height / 2];
    await page.mouse.move(x, y);
    await page.mouse.wheel(0, -200);
    await page.waitForFunction((old) => document.querySelector(".screen").shadowRoot.querySelector("svg").getAttribute("viewBox") !== old, whole);
    const near = await box();
    await page.mouse.down();
    await page.mouse.move(x - 80, y - 40, { steps: 4 });
    await page.mouse.up();
    must((await box()) !== near, "dragging does not move the screen");
    must(page.url().endsWith("/HPU"), "dragging was taken for a click");
    await page.locator(".screen").press("0");
    must((await box()) === whole, "0 does not show the whole screen");
    await page.getByLabel("Closer (+)").click();
    must((await box()) !== whole, "the button does nothing");
    must(page.complaints.length === 0, page.complaints.join("\n"));
  } finally {
    child.removeAllListeners("exit");
    child.kill();
  }
};

tests["motion: with the plant, off by a switch, by the system, and with the connection"] = async (browser) => {
  const { child, base } = await serve("hydraulic-unit", "--period", "0.2");
  try {
    const page = await open(browser, `${base}/#/screen/HPU`, { locale: "en-US" });
    const flow = (name) => page.locator(`.screen g.flow[data-id="${name}"] .run`);
    await flow("HPU/P1 HPU/F1 oil").waitFor({ state: "attached" });
    await flow("HPU/F1 HPU/header oil").waitFor({ state: "attached" });
    // the cooling pump stands, and nobody knows what goes through the main valve
    must((await flow("HPU/P3 HPU/C1 oil").count()) === 0, "a stopped pump moves something");
    must((await flow("HPU/header HPU/Y9 oil").count()) === 0, "a flow that nobody has proven");
    const moving = (page) => page.evaluate(() => document.querySelector(".screen").shadowRoot.getAnimations().filter((a) => a.playState === "running").length);
    must((await moving(page)) > 3, "nothing moves");
    // a glide that has begun may come to its end, which takes less than a second
    const stops = async (page, message) => {
      const names = () => page.evaluate(() => document.querySelector(".screen").shadowRoot.getAnimations().filter((a) => a.playState === "running").map((a) => a.animationName ?? `glide of ${a.transitionProperty}`));
      const end = Date.now() + 2000;
      let left = await names();
      while (left.length > 0 && Date.now() < end) {
        must(left.every((name) => name.startsWith("glide")), `${message}: ${left}`);
        await page.waitForTimeout(100);
        left = await names();
      }
      must(left.length === 0, `${message}: ${left}`);
    };
    // new values do not begin it again
    const rotor = page.locator('.screen g[data-id="HPU/P1"] .rot');
    await rotor.evaluate((e) => (e.mine = true));
    const pressure = page.locator('.screen g[data-id="HPU/PT1"] .value');
    const before = await pressure.textContent();
    await page.waitForFunction((old) => document.querySelector(".screen").shadowRoot.querySelector('g[data-id="HPU/PT1"] .value').textContent !== old, before);
    must(await rotor.evaluate((e) => e.mine), "the rotor was drawn anew");
    await picture(page, "motion");
    await page.getByLabel("Motion").selectOption("off");
    await stops(page, "it still moves");
    must((await flow("HPU/P1 HPU/F1 oil").count()) === 1, "without motion the flow is not seen");
    await page.getByLabel("Motion").selectOption("on");
    must((await moving(page)) > 3, "it does not move again");

    const calm = await open(browser, `${base}/#/screen/HPU`, { locale: "en-US", reducedMotion: "reduce" });
    await calm.locator('.screen g[data-id="HPU/P1"] .rot').waitFor({ state: "attached" });
    must((await calm.getByLabel("Motion").inputValue()) === "off", "the system wants less motion");
    await stops(calm, "it moves against the wish of the system");

    child.removeAllListeners("exit");
    child.kill();
    await page.getByText("no connection").waitFor();
    await stops(page, "a plant that nobody hears moves");
  } finally {
    child.removeAllListeners("exit");
    child.kill();
  }
};

tests["lines: live, unknown, earthed and dead, and what the picture is not"] = async (browser) => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const switching = path.join(folder, "switching.scenario");
  writeFileSync(switching, [
    'scenario "Switching"',
    "at 20 s open MV/QF1",
    "at 20 s open MV/QF2",
    "at 50 s open MV/QF0",
    "at 51 s close MV/QE2",
    "run 3000 s",
  ].join("\n"));
  // the disconnector does not tell where it is
  const silent = path.join(folder, "silent.plant");
  const plant = readFileSync(path.join(ROOT, "tests/switchroom.plant"), "utf8");
  writeFileSync(silent, plant.replace(/^ *state B1 .*\n/m, "").replace("MV/B1, ", ""));
  const { child, base } = await serve(silent, "--scenario", switching, "--speed", "5", "--period", "0.2");
  try {
    const page = await open(browser, `${base}/#/screen/MV`, { locale: "en-US" });
    const line = (id) => page.locator(`.screen g.flow[data-id="${id}"]`);
    const has = (id, kind) => line(id).locator(`.${kind}`).first().waitFor({ state: "attached" });
    await page.locator('.screen g[data-id="MV/Q0"] .value').getByText("closed").waitFor();
    must((await page.locator(".screen .volt, .screen .hollow").count()) === 0, "a plant in service has lines without voltage");
    const note = page.locator(".legend");
    await note.getByText("no proof: test before touching").waitFor();
    must((await note.locator("svg").count()) === 4, "not four kinds of lines");
    await picture(page, "lines-live");
    // while power flows the disconnector must be closed; then nobody knows
    await has("MV/BB busbar", "unknown");
    must((await line("MV/QF0 MV/QB1 power").locator(".volt").count()) === 0, "the intake has lost its voltage");
    await has("MV/QF1 MV/T1 power", "dead");
    await picture(page, "lines-unknown");
    await has("MV/BB busbar", "earthed");
    await has("MV/BB MV/QE2 power", "earth");
    await has("MV/QF0 MV/QB1 power", "dead");
    await picture(page, "lines-earthed");
    await page.getByLabel("Colours").selectOption("dark");
    await picture(page, "lines-dark");
    // the zoom buttons and the legend share the lower edge
    const [text, buttons] = [await note.locator("strong").boundingBox(), await page.locator(".zoom").boundingBox()];
    must(text.x + text.width <= buttons.x || text.y + text.height <= buttons.y, "the legend is under the buttons");
    must(page.complaints.length === 0, page.complaints.join("\n"));

    child.removeAllListeners("exit");
    child.kill();
    await page.getByText("no connection").waitFor();
    const dashes = await line("MV/QF1 MV/T1 power").locator(".volt").evaluate((e) => getComputedStyle(e).strokeDasharray);
    must(dashes.replaceAll("px", "") === "1, 6", `old values still say dead: ${dashes}`);
  } finally {
    child.removeAllListeners("exit");
    child.kill();
    rmSync(folder, { recursive: true, force: true });
  }
};

tests["cards: large values, an alarm on them, the one inverter that differs, a telephone, an empty trend"] = async (browser) => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const low = path.join(folder, "low.scenario");
  writeFileSync(low, 'scenario "Oil"\nat 20 s set HPU/LT1 5 %\nrun 320 s\n');
  const oil = await serve("hydraulic-unit", "--scenario", low, "--speed", "10", "--period", "0.2", "--data", path.join(folder, "data"));
  const sun = await serve("solar-small", "--scenario", "examples/solar-small/cloud-and-trip.scenario", "--speed", "4", "--period", "0.2");
  try {
    const page = await open(browser, `${oil.base}/#/screen/HPU`, { locale: "en-US" });
    const card = (id) => page.locator(`.card[data-id="${id}"]`);
    await card("HPU/PT1").locator("strong").getByText(/^\d+\.\d bar$/).waitFor();
    must((await page.locator(".card").count()) === 3, "not the three measures with alarms");
    must((await card("HPU/LT1").locator(".gauge .usual").count()) === 1, "no normal range");
    await card("HPU/LT1").locator(".spark .line").waitFor({ state: "attached" });
    await page.locator('.card.bad.urgent[data-id="HPU/LT1"]').getByText("Oil level very low").waitFor();
    await picture(page, "cards");
    // a card opens its equipment and makes room for it, by keyboard too
    await card("HPU/LT1").press("Enter");
    await page.locator(".faceplate").waitFor();
    must(await page.locator(".cards").isHidden(), "cards and faceplate share the place");
    await page.keyboard.press("Escape");
    await card("HPU/LT1").waitFor();
    // nothing chosen: something is offered
    await page.goto(`${oil.base}/#/trend`);
    await page.locator(".choices").getByRole("button", { name: "HPU/PT1" }).click();
    await page.locator('tr[data-id="HPU/PT1"]').waitFor();
    must(await page.locator(".choices").isHidden(), "still offered");

    const field = await open(browser, `${sun.base}/#/screen/PV`, { locale: "en-US" });
    await field.locator('.screen g.odd[data-id="PV/INV07/PAC"]').waitFor({ state: "attached" });
    must((await field.locator('.screen g.odd[data-id="PV/INV06/PAC"]').count()) === 0, "all differ");
    // without a history on the server: what the page has seen
    await field.locator('.card[data-id="PV/G1"] .spark .line').waitFor({ state: "attached" });
    await picture(field, "field");
    const small = await open(browser, `${sun.base}/#/screen/GRID`, { locale: "tr-TR", viewport: { width: 390, height: 800 } });
    await small.locator('.card[data-id="GRID/P"] strong').getByText("kW").waitFor();
    must(await small.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "wider than a telephone");
    must((await small.locator(".drawing").boundingBox()).height > 150, "no room for the drawing");
    must([page, field, small].every((p) => p.complaints.length === 0), [page, field, small].flatMap((p) => p.complaints).join("\n"));
    await picture(small, "cards-telephone");
  } finally {
    for (const { child } of [oil, sun]) {
      child.removeAllListeners("exit");
      child.kill();
    }
    rmSync(folder, { recursive: true, force: true });
  }
};

/** A server with people who may command and one who may not, and the commander beside it. */
async function commanded(example, more) {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const [data, plant] = [path.join(folder, "data"), path.join(folder, "plant.plant")];
  writeFileSync(plant, readFileSync(path.join(ROOT, "examples", example, "plant.plant"), "utf8") + more);
  for (const name of ["ada", "ben"]) execFileSync(BINARY, ["user", "add", data, name, "operate"], { input: "a long password\n" });
  execFileSync(COMMANDER, ["allow", data, "ada"]);
  const { child, base } = await serve(plant, "--data", data, "--period", "0.2");
  const running = [child];
  return {
    base,
    async start() {
      const commander = spawn(COMMANDER, ["serve", plant, "--data", data], { cwd: ROOT, stdio: ["ignore", "pipe", "inherit"] });
      running.push(commander);
      await new Promise((resolve) => commander.stdout.once("data", resolve));
      return commander;
    },
    end() {
      for (const one of running) {
        one.removeAllListeners("exit");
        one.kill();
      }
      rmSync(folder, { recursive: true, force: true });
    },
  };
}

async function signIn(page, labels, name) {
  await page.getByLabel(labels[0], { exact: true }).fill(name);
  await page.getByLabel(labels[1], { exact: true }).fill("a long password");
  await page.keyboard.press("Enter");
  await page.waitForSelector(".screen");
}

tests["commands: permission, password, a condition, twice, by keyboard, the journal"] = async (browser) => {
  const lab = await commanded("hydraulic-unit", '\ncondition HPU/P2 start needs HPU/TT1 < 5 C "Not cold enough for two"\n');
  try {
    const page = await open(browser, lab.base, { locale: "en-US" });
    await signIn(page, ["Name", "Password"], "ada");
    await page.locator(".simulated").getByText("Simulated plant").waitFor();
    await page.goto(`${lab.base}/#/screen/HPU?open=HPU/P1`);
    const panel = page.locator(".commands");
    await panel.getByText("stationowl-command is not running").waitFor();
    const commander = await lab.start();
    // by keyboard from here on
    const password = panel.getByLabel("Your password once more");
    await password.focus();
    await page.keyboard.type("not the password");
    await page.keyboard.press("Enter");
    await panel.getByText("password is wrong").waitFor();
    await password.fill("a long password");
    await page.keyboard.press("Enter");
    const button = (name) => panel.getByRole("button", { name, exact: true });
    await panel.locator("button:enabled", { hasText: "Start" }).waitFor();
    await button("Start").focus();
    await page.keyboard.press("Enter");
    // the question has the focus and no button, so that Enter twice is not enough
    await panel.locator(".question:focus").waitFor();
    await panel.getByText("HPU/LT1 > 15 %, now").waitFor();
    await page.keyboard.press("Enter");
    must(await panel.locator(".question").isVisible(), "confirmed by accident");
    await picture(page, "command-question");
    // Escape gives up the command and not the faceplate
    await page.keyboard.press("Escape");
    await panel.getByText("Left. Nothing was sent.").waitFor();
    must(await page.locator(".faceplate").isVisible(), "the faceplate is gone");
    for (const [name, state] of [["Start", "running"], ["Stop", "stopped"]]) {
      await panel.locator("button:enabled", { hasText: name }).focus();
      await page.keyboard.press("Enter");
      await panel.locator(".question:focus").waitFor();
      await page.keyboard.press("Tab");
      await page.keyboard.press("Enter");
      await panel.getByText(/^(Done: the equipment shows it|The equipment showed this already)/).waitFor();
      await page.locator('.screen g[data-id="HPU/RUN1"]').getByText(state).waitFor();
    }
    // held back, with the reason beside the button; the password is not asked for again
    await page.goto(`${lab.base}/#/screen/HPU?open=HPU/P2`);
    await panel.getByText("Not cold enough for two: needs HPU/TT1 < 5 C").waitFor();
    must(await button("Start").isDisabled(), "a start that is held back can be pressed");
    must(await button("Stop").isEnabled(), "a stop is held back");
    await picture(page, "command-held");
    await page.goto(`${lab.base}/#/screen/HPU?open=HPU/T1`);
    await page.locator(".faceplate").getByText("LT1").first().waitFor();
    must((await panel.count()) === 0, "a tank has commands");
    // everything is written down
    await page.goto(`${lab.base}/#/commands`);
    const rows = page.locator("tbody tr");
    await rows.filter({ hasText: "HPU/P1 Stop" }).filter({ hasText: "confirmed" }).waitFor();
    must((await rows.filter({ hasText: "Left. Nothing was sent." }).count()) === 1, "what was left is not told");
    await picture(page, "commands-log");
    // the commander ends: nothing to press any more
    await page.goto(`${lab.base}/#/screen/HPU?open=HPU/P1`);
    await panel.locator("button:enabled", { hasText: "Start" }).waitFor();
    commander.kill();
    await panel.getByText("stationowl-command is not running").waitFor();
    must(await button("Start").isDisabled(), "nobody would hear it");
    must(page.complaints.length === 0, page.complaints.join("\n"));

    const other = await open(browser, lab.base, { locale: "en-US" });
    await lab.start();
    await signIn(other, ["Name", "Password"], "ben");
    await other.goto(`${lab.base}/#/screen/HPU?open=HPU/P1`);
    await other.locator(".faceplate").getByText("RUN1").first().waitFor();
    await other.waitForTimeout(1000);
    must(!(await other.locator(".commands").isVisible()), "somebody without the permission sees commands");
  } finally {
    lab.end();
  }
};

for (const [example, more, place, tag, order, state] of [
  ["pump-station", '\ncommand modbus tcp "10.0.2.10:502"\n  PS/V1 open coil 0\n  PS/V1 close coil 1\n', "PS?open=PS/V1", "PS/V1P", "Kapat", "closed"],
  ["solar-small", '\ncommand modbus tcp "10.0.1.20:502"\n  GRID/Q1 open coil 0\n  GRID/Q1 close coil 1\n  GRID/Q1 reset coil 2\n', "GRID?open=GRID/Q1", "GRID/CB", "Aç", "open"],
]) {
  tests[`commands: ${example}, in Turkish`] = async (browser) => {
    const lab = await commanded(example, more);
    try {
      await lab.start();
      const page = await open(browser, lab.base, { locale: "tr-TR", colorScheme: "dark" });
      await signIn(page, ["Ad", "Parola"], "ada");
      await page.goto(`${lab.base}/#/screen/${place}`);
      const panel = page.locator(".commands");
      await panel.getByLabel("Komut vermek için parolanız").fill("a long password");
      await page.keyboard.press("Enter");
      await panel.locator("button:enabled", { hasText: order }).click();
      await panel.getByRole("button", { name: `Uygula: ${order}` }).click();
      await panel.getByText("Yapıldı: ekipman gösteriyor.").waitFor();
      await page.locator(`.screen g[data-id="${tag}"]`).getByText(state).waitFor();
      await picture(page, `command-${example}`);
      // whoever signs out has to type the password again
      await page.getByRole("button", { name: "Oturumu kapat" }).click();
      await signIn(page, ["Ad", "Parola"], "ada");
      // the page is still where it was; to go to the same address would load it again amid its questions
      must(page.url() === `${lab.base}/#/screen/${place}`, `signing in leads to ${page.url()}`);
      await panel.getByLabel("Komut vermek için parolanız").waitFor();
      must(page.complaints.length === 0, page.complaints.join("\n"));
    } finally {
      lab.end();
    }
  };
}

tests["mqtt: values of a broker beside those of a device"] = async (browser) => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const { child, base } = await serve("well-field", "--period", "0.2", "--data", folder);
  try {
    const page = await open(browser, base, { locale: "en-US" });
    // the wells over MQTT, the tank over Modbus
    await page.locator('.screen g[data-id="WF/W2/PT"]').getByText("bar").waitFor();
    await page.locator('.screen g[data-id="WF/LT1"]').getByText("%").waitFor();
    await page.goto(`${base}/#/screen/WF?open=WF/W1/P`);
    const panel = page.locator(".faceplate");
    await panel.getByText("mqtt 10.0.3.5:1883 / wells/1/pump pressure.bar").waitFor();
    const { good, tags } = await (await fetch(`${base}/api/status`)).json();
    must(good === tags && tags === 16, `${good} of ${tags} are good`);
    await picture(page, "mqtt-wells");
    must(page.complaints.length === 0, page.complaints.join("\n"));
  } finally {
    child.kill();
  }
};

tests["alarms: raised, acknowledged, returned, shelved, in the journal"] = async (browser) => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const scenario = path.join(folder, "low.scenario");
  // twenty times faster: the oil is gone after 2 s and back after 15 s
  writeFileSync(scenario, 'scenario "Oil"\nat 40 s set HPU/LT1 5 %\nat 300 s release HPU/LT1\nrun 320 s\n');
  const args = ["--scenario", scenario, "--speed", "20", "--period", "0.2", "--data", path.join(folder, "data")];
  const { child, base } = await serve("hydraulic-unit", ...args);
  try {
    const page = await open(browser, base, { locale: "en-US" });
    await page.locator("a.counts").click();
    must((await page.locator('.bar a[aria-current="page"]').getAttribute("href")) === "#/alarms", "the open view is not marked in the bar");
    const row = (id) => page.locator(`tr[data-id="${id}"]`);
    // the pressure was low at the start and nobody has seen it
    await row("HPU/PT1/low_low").getByText("returned, not acknowledged").waitFor();
    await row("HPU/LT1/low_low").getByText("active").waitFor();
    const order = await page.locator("tr[data-id]").evaluateAll((rows) => rows.map((r) => r.dataset.id));
    must(order[0] === "HPU/LT1/low_low", `the newest urgent alarm is not the first: ${order}`);
    await picture(page, "alarms");
    const ack = (id) => row(id).getByRole("button", { name: "Acknowledge" });
    await ack("HPU/PT1/low_low").click();
    await page.getByText("Write your name first").waitFor();
    await page.getByLabel("Your name").fill("ada");
    await ack("HPU/PT1/low_low").click();
    // it is over; its place is kept while the pointer is there
    await page.locator('tr.gone[data-id="HPU/PT1/low_low"]').waitFor();
    await page.mouse.move(5, 5);
    await row("HPU/PT1/low_low").waitFor({ state: "detached" });
    await ack("HPU/LT1/low_low").click();
    await row("HPU/LT1/low_low").getByText("acknowledged", { exact: true }).waitFor();
    await row("HPU/LT1/low_low").getByRole("combobox").selectOption({ label: "1 h" });
    await page.mouse.move(5, 5);
    await row("HPU/LT1/low_low").waitFor({ state: "detached" });
    await page.getByRole("link", { name: "Shelved (1)" }).click();
    await row("HPU/LT1/low_low").getByText("shelved until").waitFor();
    await row("HPU/LT1/low_low").getByRole("button", { name: "Unshelve" }).click();
    await page.mouse.move(5, 5);
    await page.getByText("Nothing is shelved.").waitFor();
    // acknowledged and then over: gone without a further word
    await page.getByRole("link", { name: /^Alarms \(/ }).click();
    await row("HPU/LT1/low_low").waitFor({ state: "detached" });
    await page.locator(".tabs").getByText("Journal").click();
    const lines = page.locator("table.alarms tbody tr");
    await page.getByLabel("Find in text or place").fill("lt1");
    await page.waitForFunction(() => {
      const rows = [...document.querySelectorAll("table.alarms tbody tr")];
      const over = rows.some((r) => r.textContent.includes("back to normal"));
      return over && rows.length > 4 && rows.every((r) => r.textContent.includes("HPU/LT1"));
    });
    await picture(page, "journal");
    const all = (await lines.allTextContents()).join("|");
    for (const word of ["raised", "acknowledged", "shelved until", "unshelved", "back to normal", "ada"]) {
      must(all.includes(word), `${word} is not in the journal: ${all}`);
    }
    const [file] = await Promise.all([page.waitForEvent("download"), page.getByText("CSV").click()]);
    const csv = readFileSync(await file.path(), "utf8");
    must(csv.startsWith("time,subject,change,text,value,by") && csv.includes("ada"), csv);
    // from the alarm to its place
    await lines.first().getByRole("link", { name: "HPU/LT1" }).click();
    await page.locator('.screen g.marked[data-id="HPU/LT1"]').waitFor();
    await picture(page, "marked");
    must(page.complaints.length === 0, page.complaints.join("\n"));
  } finally {
    child.removeAllListeners("exit");
    child.kill();
    rmSync(folder, { recursive: true });
  }
};

tests["trend: a peak of one second in a day, zoom, pan, cursor, CSV"] = async (browser) => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const scenario = path.join(folder, "peak.scenario");
  // twenty times faster: at 5 % for one second
  writeFileSync(scenario, 'scenario "Peak"\nat 40 s set HPU/LT1 5 %\nat 60 s release HPU/LT1\nrun 100 s\n');
  const args = ["--scenario", scenario, "--speed", "20", "--period", "0.2", "--data", path.join(folder, "data")];
  const { child, base } = await serve("hydraulic-unit", ...args);
  try {
    const address = `${base}/#/trend?tags=HPU/PT1,HPU/PT2,HPU/LT1,HPU/RUN1&seconds=86400`;
    const page = await open(browser, address, { locale: "en-US" });
    const charts = page.locator(".plots .chart");
    // bar, percent and the state: three scales
    await charts.nth(2).waitFor();
    must((await charts.count()) === 3, `${await charts.count()} charts instead of 3`);
    const lowest = page.locator('tr[data-id="HPU/LT1"] td:nth-child(4)');
    await lowest.getByText("5.0 %", { exact: true }).waitFor();
    const last = page.locator('tr[data-id="HPU/LT1"] td:nth-child(6)');
    await page.waitForFunction(() => {
      const text = document.querySelector('tr[data-id="HPU/LT1"] td:nth-child(6)')?.textContent;
      return parseFloat(text ?? "") > 20;
    });
    const tall = await charts.nth(1).locator(".band").evaluate((band) => band.getBBox().height);
    must(tall > 60, `the peak is ${tall} pixels high`);
    must((await last.textContent()) !== "5.0 %", "the peak is still there");
    // ten minutes, then closer three times
    await page.getByLabel("Time window").selectOption({ label: "last 10 minutes" });
    for (let i = 0; i < 6; i++) await page.getByLabel("Closer").click();
    await page.waitForFunction(() => location.hash.endsWith("seconds=10"));
    const line = charts.nth(0).locator(".trend").first();
    await page.waitForFunction(() => document.querySelector(".plots .trend")?.getBBox().width > 100);
    const box = await charts.nth(0).boundingBox();
    await page.mouse.move(box.x + box.width * 0.9, box.y + 80);
    must((await page.locator(".readout:visible").count()) === 3, "the cursor is not in every chart");
    await picture(page, "trend");
    await page.mouse.down();
    await page.mouse.move(box.x + box.width * 0.95, box.y + 80, { steps: 4 });
    await page.mouse.up();
    await page.waitForFunction(() => /&to=\d+$/.test(location.hash));
    must((await page.getByRole("button", { name: "Live" }).getAttribute("aria-pressed")) === "false", "still live");
    await page.getByRole("button", { name: "Live" }).click();
    await page.waitForFunction(() => !location.hash.includes("&to="));
    await line.waitFor();
    const [file] = await Promise.all([page.waitForEvent("download"), page.getByText("CSV").click()]);
    const csv = readFileSync(await file.path(), "utf8");
    must(csv.startsWith("tag,time,last,low,high,unit\nHPU/PT1,"), csv.slice(0, 200));
    await page.getByLabel("Remove: HPU/PT1").click();
    must((await page.locator("tr[data-id] .key").first().getAttribute("class")) === "key s2", "a colour has changed");
    // typed as by a hand: WebKit tells no change of a text that was put there
    await page.getByLabel("Add a tag").pressSequentially("HPU/TT1");
    await page.getByLabel("Add a tag").press("Enter");
    await charts.nth(3).waitFor();
    must(page.complaints.length === 0, page.complaints.join("\n"));
  } finally {
    child.removeAllListeners("exit");
    child.kill();
    rmSync(folder, { recursive: true, force: true });
  }
};

tests["faceplate: values, limits, a small trend"] = async (browser) => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const { child, base } = await serve("hydraulic-unit", "--speed", "20", "--period", "0.2", "--data", folder);
  try {
    const page = await open(browser, `${base}/#/screen/HPU`, { locale: "en-US" });
    await page.locator('.screen g.symbol[data-id="HPU/T1"]').click();
    const plate = page.locator(".faceplate");
    await plate.getByRole("heading", { name: "T1 Oil tank" }).waitFor();
    must(page.url().endsWith("?open=HPU%2FT1"), page.url());
    await plate.getByText(/^\d+\.\d %$/).first().waitFor();
    must((await plate.locator(".gauge .limit").count()) >= 3, "the limits are missing");
    await plate.getByText("modbus tcp 10.0.0.5:502").first().waitFor();
    await plate.locator(".chart .trend").first().waitFor();
    await page.waitForFunction(() => document.querySelector(".faceplate .trend")?.getAttribute("d") !== "");
    await plate.locator(".chart").first().hover();
    await plate.locator(".readout strong").first().waitFor();
    await picture(page, "faceplate");
    await plate.getByLabel("Close").click();
    await plate.waitFor({ state: "detached" });
    // by keyboard, and a value of the header, which is no equipment
    await page.locator('.screen g[data-id="HPU/PT1"]').press("Enter");
    await plate.getByRole("heading", { name: "PT1" }).first().waitFor();
    await page.keyboard.press("Escape");
    await plate.waitFor({ state: "detached" });
    await page.goBack();
    await plate.waitFor();
    // also when the focus is somewhere else
    await page.locator("nav a").first().focus();
    await page.keyboard.press("Escape");
    await plate.waitFor({ state: "detached" });
    must(page.complaints.length === 0, page.complaints.join("\n"));
  } finally {
    child.removeAllListeners("exit");
    child.kill();
    rmSync(folder, { recursive: true, force: true });
  }
};

/** A PNG that is made here: a drum in front of a wall, so that a picture of it can be looked at. */
function photograph(width, height) {
  const row = (y) => {
    const line = Buffer.alloc(1 + width * 3);
    for (let x = 0; x < width; x++) {
      const [dx, dy] = [(x / width - 0.5) / 0.22, (y / height - 0.55) / 0.36];
      const drum = Math.abs(dx) < 1 && Math.abs(dy) < 1;
      const light = drum ? 70 + 150 * Math.sqrt(1 - dx * dx) : 120 + (60 * y) / height;
      line.set(drum ? [light * 0.4, light * 0.65, light] : [light, light * 0.97, light * 0.9], 1 + x * 3);
    }
    return line;
  };
  const chunk = (name, data) => {
    const out = Buffer.alloc(data.length + 12);
    out.writeUInt32BE(data.length, 0);
    out.write(name, 4, "latin1");
    data.copy(out, 8);
    out.writeUInt32BE(zlib.crc32(out.subarray(4, data.length + 8)), data.length + 8);
    return out;
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width, 0);
  head.writeUInt32BE(height, 4);
  head.set([8, 2, 0, 0, 0], 8);
  const lines = Buffer.concat(Array.from({ length: height }, (_, y) => row(y)));
  return Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), chunk("IHDR", head), chunk("IDAT", zlib.deflateSync(lines)), chunk("IEND", Buffer.alloc(0))]);
}

tests["photo: in the faceplate, large, missing, and nowhere else"] = async (browser) => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const plant = path.join(folder, "plant");
  cpSync(path.join(ROOT, "examples/hydraulic-unit"), plant, { recursive: true });
  const file = path.join(plant, "plant.plant");
  writeFileSync(file, readFileSync(file, "utf8") + '\nset HPU/T1 photo "t1.png"\nset HPU/P1 photo "gone.png"\n');
  mkdirSync(path.join(plant, "photos"));
  writeFileSync(path.join(plant, "photos/t1.png"), photograph(1200, 900));
  const { child, base } = await serve(plant, "--period", "0.2", "--data", path.join(folder, "data"));
  try {
    for (const [colorScheme, locale, name, larger, none] of [
      ["light", "en-US", "Photo of T1 Oil tank", "show it larger", "The photo cannot be shown."],
      ["dark", "tr-TR", "Fotoğraf: T1 Yağ tankı", "büyüt", "Fotoğraf gösterilemiyor."],
    ]) {
      const page = await open(browser, `${base}/#/screen/HPU`, { colorScheme, locale });
      const asked = [];
      page.on("request", (r) => r.url().includes("/api/photo") && asked.push(r.url()));
      await page.locator('.screen g.symbol[data-id="HPU/F1"]').click();
      const plate = page.locator(".faceplate");
      await plate.waitFor();
      must((await page.locator("img, .photo").count()) === 0 && asked.length === 0, "a photo where there is none");
      await page.locator('.screen g.symbol[data-id="HPU/T1"]').click();
      const small = plate.locator("button.photo img");
      await small.waitFor();
      await page.waitForFunction(() => document.querySelector("button.photo img")?.naturalWidth === 1200);
      must((await small.getAttribute("alt")) === name, await small.getAttribute("alt"));
      const box = await small.boundingBox();
      must(box.width < 330 && box.height < 260, `it is ${box.width} wide and ${box.height} high`);
      await plate.locator(".now strong").first().waitFor();
      await small.scrollIntoViewIfNeeded();
      await picture(page, `photo-${colorScheme}`);
      const button = plate.getByRole("button", { name: `${name}, ${larger}` });
      await button.click();
      const large = page.locator("dialog.photo img");
      await large.waitFor();
      await page.waitForFunction(() => document.querySelector("dialog.photo img")?.naturalWidth === 1200);
      const wide = await large.boundingBox();
      const bar = await page.locator("header").boundingBox();
      must(wide.y >= bar.y + bar.height, "it covers the bar with the alarms");
      must(wide.width > 2 * box.width && wide.x >= 0 && wide.y + wide.height <= 800, `large it is ${JSON.stringify(wide)}`);
      must(Math.abs(wide.width / wide.height - 4 / 3) < 0.02, "it is out of shape");
      await picture(page, `photo-${colorScheme}-large`);
      // one Escape closes the photo, the next one the faceplate
      await page.keyboard.press("Escape");
      await large.waitFor({ state: "hidden" });
      must(await plate.isVisible(), "the faceplate went with the photo");
      await button.press("Enter");
      await large.click();
      await large.waitFor({ state: "hidden" });
      await page.keyboard.press("Escape");
      await plate.waitFor({ state: "detached" });
      must(page.complaints.length === 0, page.complaints.join("\n"));
      await page.locator('.screen g.symbol[data-id="HPU/P1"]').click();
      await plate.getByText(none).waitFor();
      must((await plate.locator("img").count()) === 0, "a broken picture is shown");
      const other = page.complaints.filter((c) => !c.includes("404"));
      must(other.length === 0, other.join("\n"));
      await page.close();
    }
  } finally {
    child.removeAllListeners("exit");
    child.kill();
    rmSync(folder, { recursive: true, force: true });
  }
};

tests["Turkish: page, plant and numbers, and everything fits"] = async (browser) => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const { child, base } = await serve("hydraulic-unit", "--speed", "20", "--period", "0.2", "--data", folder);
  try {
    const page = await open(browser, `${base}/#/screen/HPU?open=HPU/T1`, { locale: "tr-TR" });
    await page.locator("nav").getByText("Hidrolik güç ünitesi").waitFor();
    await page.locator(".faceplate").getByText(/^\d+,\d %$/).first().waitFor();
    await page.locator('.screen g[data-id="HPU/RUN1"]').getByText("çalışıyor").waitFor();
    await page.locator('.screen g[data-id="HPU/LT1"]').getByText(/^\d+,\d %$/).waitFor();
    // no value is wider than its field
    const wide = await page.locator(".screen").evaluate((host) =>
      [...host.shadowRoot.querySelectorAll("g[data-id]:has(.field)")]
        .filter((g) => {
          const field = g.querySelector(".field").getBBox();
          return [...g.querySelectorAll("text")].some((x) => x.getBBox().x < field.x || x.getBBox().x + x.getBBox().width > field.x + field.width);
        })
        .map((g) => g.dataset.id),
    );
    must(wide.length === 0, `wider than their fields: ${wide}`);
    await picture(page, "turkish");
    for (const width of [1280, 700]) {
      await page.setViewportSize({ width, height: 800 });
      for (const place of ["#/screen/HPU", "#/alarms", "#/journal", "#/trend?tags=HPU/PT1&seconds=600"]) {
        await page.goto(`${base}/${place}`);
        await page.waitForTimeout(150);
        const over = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
        must(over <= 0, `${place} is ${over} pixels wider than a window of ${width}`);
      }
    }
    // the other language at once, with the plant's own texts
    await page.goto(`${base}/#/screen/HPU`);
    await page.locator("header select").first().selectOption("en");
    await page.locator("nav").getByText("Hydraulic power unit").waitFor();
    await page.locator('.screen g[data-id="HPU/RUN1"]').getByText("running").waitFor();
    must(page.complaints.length === 0, page.complaints.join("\n"));
  } finally {
    child.removeAllListeners("exit");
    child.kill();
    rmSync(folder, { recursive: true, force: true });
  }
};

/** Three weeks of a small board, as the server would tell them: a day out of sight, a counter that began anew. */
function amounts(address) {
  const by = new URL(address).searchParams;
  const shifts = by.get("by").includes("shift") ? [["EARLY", "Early shift"], ["LATE", "Late shift"], ["", ""]] : [["", ""]];
  const lines = [
    { depth: 0, id: "A/M1", label: "Intake", after: "", origin: "counter" },
    { depth: 1, id: "A/F1", label: "Press shop with a long name", after: "A/M1", origin: "counter" },
    { depth: 1, id: "A/F2", label: "Offices", after: "A/M1", origin: "power" },
    { depth: 1, label: "", after: "A/M1", origin: "rest" },
  ];
  const groups = [];
  for (let day = 1; day <= 20; day++) {
    shifts.forEach(([period], i) => {
      const weekend = (day + 4) % 7 > 4;
      const base = (weekend ? 300 : 900 + 40 * (day % 5)) / (i + 1);
      const seen = day === 9 ? 0 : day === 10 ? 0.4 : 1;
      const sum = (part) => ({ taken: base * part * seen, given: 0, reactive: part === 1 ? base * 0.3 : null, known: seen, unsure: day === 10 && i === 0 ? 120 * part : 0, restarts: day === 12 && part === 0.6 ? 1 : 0 });
      groups.push({ time: `2027-03-${String(day).padStart(2, "0")}`, period, length: 28_800_000, sums: [1, 0.6, 0.35, 0.05].map(sum) });
    });
  }
  return { from: 0, to: 1, clock: "utc +01:00 summer eu", at: "2027-03-01", before: "2027-02-01", shifts: true, tariffs: false, periods: shifts.slice(0, -1).map(([id, label]) => ({ id, label })), lines, groups };
}

tests["energy: bars, what hangs on what, shifts, what was not seen, a telephone"] = async (browser) => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const { child, base } = await serve("factory-supply", "--speed", "50", "--data", folder);
  try {
    const page = await open(browser, base);
    await page.getByRole("link", { name: "Energy", exact: true }).click();
    // what is counted now
    const intake = page.locator(".amounts tbody tr").first();
    await intake.locator("td").nth(2).filter({ hasText: /^[1-9]/ }).waitFor();
    await page.locator(".bars .bar").first().waitFor();
    await page.getByLabel("Divide").selectOption("tariff");
    await page.waitForFunction(() => location.hash.includes("split=tariff"));
    await page.locator(".amounts th", { hasText: "Peak" }).waitFor();
    await page.getByRole("link", { name: "LV/F1/Q", exact: true }).click();
    await page.locator("h3", { hasText: "LV/F1/Q" }).waitFor();
    must((await page.locator(".amounts tr.chosen").count()) === 1, "not one line is marked");
    const csv = await page.locator(".page a[download]").getAttribute("href");
    const table = await (await fetch(base + csv)).text();
    must(table.startsWith("time,period,where") && table.includes("LV/F1/Q"), table.slice(0, 200));
    await picture(page, "energy-now");
    must(await page.getByLabel("Later").isDisabled(), "there is a tomorrow");
    await page.getByLabel("Earlier").click();
    await page.getByText("Nothing was counted in this time.").waitFor();
    must(!(await page.getByLabel("Later").isDisabled()), "no way back");

    await page.route("**/api/energy?*", (route) => route.fulfill({ json: amounts(route.request().url()) }));
    await page.goto(`${base}/#/energy?span=month&at=2027-03-01&split=shift`);
    await page.getByText("March 2027").waitFor();
    must((await page.locator(".bars .place").count()) === 31, "not every day has its place");
    must((await page.locator(".bars .partly").count()) === 2, "what was not seen is not hatched");
    await picture(page, "energy-month");
    const box = await page.locator(".bars").boundingBox();
    await page.mouse.move(box.x + 58 + ((box.width - 68) / 31) * 9.5, box.y + 100);
    const told = await page.locator(".bars .readout").textContent();
    must(told.includes("10 March") || told.includes("March 10"), told);
    must(told.includes("not seen: 60%") && told.includes("120.0 kWh") && told.includes("Early shift"), told);
    await picture(page, "energy-hover");
    await page.locator(".bars").focus();
    await page.keyboard.press("ArrowRight");
    must((await page.locator(".bars .readout").isVisible()), "the keyboard shows nothing");
    must(page.complaints.length === 0, page.complaints.join("\n"));

    const phone = await open(browser, base, { viewport: { width: 390, height: 844 }, colorScheme: "dark", locale: "tr-TR" });
    await phone.route("**/api/energy?*", (route) => route.fulfill({ json: amounts(route.request().url()) }));
    await phone.goto(`${base}/#/energy?span=month&at=2027-03-01&split=shift&of=A%2FF1`);
    await phone.getByText("Mart 2027").waitFor();
    must(await phone.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "wider than the telephone");
    await picture(phone, "energy-phone");
    must(phone.complaints.length === 0, phone.complaints.join("\n"));
  } finally {
    child.kill();
    rmSync(folder, { recursive: true, force: true });
  }
};

/** A report as the server tells it, with enough alarms for two sheets of paper. */
function dayReport(address) {
  const month = address.includes("name=MONTHLY");
  const turkish = address.includes("lang=tr");
  const hour = 3_600_000;
  const alarms = Array.from({ length: 42 }, (_, i) => ({
    id: `LV/F${i + 1}/Q/POS/fault`, text: turkish ? "Kesici arızası" : "Breaker fault", priority: ["urgent", "high", "medium", "low"][i % 4],
    raised: 43 - i, on: (i + 1) * 400_000, acknowledged: i % 3, waited: 300_000 * (i % 3), longest: 300_000, open: i === 4,
  }));
  return {
    name: month ? "MONTHLY" : "DAILY", label: month ? "Monthly report" : turkish ? "Günlük rapor" : "Daily report", each: month ? "month" : "day",
    at: month ? "2027-03-01" : "2027-03-09", before: month ? "2027-02-01" : "2027-03-08", ...(month ? {} : { after: "2027-03-10" }),
    from: month ? "2027-03-01T00:00" : "2027-03-09T00:00", to: "2027-03-10T00:00", clock: "utc +03:00", whole: !month, known: 0.94,
    services: [{ id: "MV/T1/T/OIL", text: turkish ? "Yağ numunesi al" : "Take an oil sample", open: true }, { id: "UTIL/D2/D/CLEAN", text: "Clean fan and heat sink", at: "2027-03-09T09:30", by: "ada", note: "new filter" }],
    notable: [{ what: "unseen", part: 0.06 }, { what: "away", id: "10.0.0.2:502/7", time: 0.75 * hour }, { what: "open", times: 1 }, { what: "due", times: 1 }, { what: "often", id: alarms[0].id, times: 43 }, { what: "long", id: alarms[41].id, time: alarms[41].on }],
    energy: [
      { depth: 0, label: "Incomer", after: "", id: "MV/E0", origin: "counter", taken: 41250.4, given: 0, reactive: 9120.3, known: 0.94, unsure: 0 },
      { depth: 1, label: "Press shop", after: "MV/E0", id: "LV/F1/Q", origin: "power", taken: 21000, given: 0, reactive: null, known: 0.94, unsure: 120 },
      { depth: 1, label: "", after: "MV/E0", origin: "rest", taken: 820.1, given: 0, reactive: null, known: 0.94, unsure: 0 },
    ],
    alarms,
    machines: [{ id: "HALL/FAN/RUN", label: "Extraction fan", ran: 20.5 * hour, starts: 3, known: 1 }, { id: "HALL/P1/RUN", label: "Main pump", ran: 2 * hour, starts: 11, known: 0.94 }],
    devices: [{ place: "10.0.0.2:502/7", lost: 2, away: 0.75 * hour, open: true }],
    values: [
      { id: "MV/E0/P", label: "Power", unit: "kW", digits: 1, lowest: 220.4, lowest_at: "2027-03-09T03:12", highest: 2810, highest_at: "2027-03-09T10:40", mean: 1718.8, known: 0.94 },
      { id: "MV/T1/TW", label: "Winding", unit: "C", digits: 1, mean: null, known: 0 },
    ],
  };
}

tests["reports: a day that is over, on a screen, on paper, on a telephone"] = async (browser) => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const { child, base } = await serve("factory-supply", "--data", folder);
  try {
    const page = await open(browser, base);
    await page.getByRole("link", { name: "Reports", exact: true }).click();
    await page.getByText("No day is closed yet.").waitFor();
    const mock = async (at) => {
      const reports = ["DAILY", "MONTHLY"].map((name) => ({ name, label: name === "DAILY" ? "Daily report" : "Monthly report", each: name === "DAILY" ? "day" : "month", first: "2027-01-01", last: "2027-03-10" }));
      await at.route("**/api/reports?*", (route) => route.fulfill({ json: route.request().url().includes("name=") ? dayReport(route.request().url()) : { reports } }));
    };
    await mock(page);
    await page.goto(`${base}/#/reports?name=DAILY&at=2027-03-09`);
    await page.getByRole("heading", { name: "Daily report: Tuesday, March 9, 2027" }).waitFor();
    const stands = await page.locator(".stands").textContent();
    must(stands.includes("6%") && stands.includes("45 min") && stands.includes("43 ×"), stands);
    must((await page.locator(".report section").count()) === 6, "not every table is there");
    const served = await page.locator(".report section").nth(5).textContent();
    must(served.includes("became due, still due at the end") && served.includes("09:30") && served.includes("ada"), served);
    must((await page.locator(".report section").nth(4).locator("tbody tr").nth(1).textContent()).includes("not seen: 100%"), "a value that nobody saw is not told");
    must((await page.locator(".paper:visible").count()) === 0, "what is for paper is on the screen");
    await picture(page, "report-day");
    await page.getByLabel("Later").click();
    await page.waitForFunction(() => location.hash === "#/reports?name=DAILY&at=2027-03-10");
    await page.getByRole("link", { name: "Monthly report" }).click();
    await page.getByRole("heading", { name: "Monthly report: March 2027" }).waitFor();
    await page.getByText("It is not over yet.").waitFor();
    must(await page.getByLabel("Later").isDisabled(), "there is a later month");

    // on paper there is the report and nothing else, in light colours
    await page.goto(`${base}/#/reports?name=DAILY&at=2027-03-09`);
    await page.getByRole("heading", { name: "Daily report: Tuesday" }).waitFor();
    await page.evaluate(() => document.documentElement.setAttribute("data-theme", "dark"));
    await page.emulateMedia({ media: "print" });
    for (const gone of ["header", ".tree", ".who"]) must(!(await page.locator(gone).first().isVisible()), `${gone} is printed`);
    must(await page.getByText("Simulated plant").last().isVisible(), "paper does not say that the values are calculated");
    must((await page.evaluate(() => getComputedStyle(document.body).backgroundColor)) === "rgb(255, 255, 255)", "dark paper");
    // only Chromium makes a PDF without a dialog
    if (browser.browserType().name() === "chromium") {
      const pdf = await page.pdf({ preferCSSPageSize: true, ...(PICTURES ? { path: path.join(PICTURES, "report.pdf") } : {}) });
      const sheets = (pdf.toString("latin1").match(/\/Type \/Page\b(?!s)/g) ?? []).length;
      must(sheets === 3, `${sheets} sheets of paper`);
      must(/\/MediaBox \[0 0 59[45](\.\d+)? 84[12](\.\d+)?\]/.test(pdf.toString("latin1")), "the paper is not A4");
    }
    must(page.complaints.length === 0, page.complaints.join("\n"));

    const phone = await open(browser, base, { viewport: { width: 390, height: 844 }, colorScheme: "dark", locale: "tr-TR" });
    await mock(phone);
    await phone.goto(`${base}/#/reports?name=DAILY&at=2027-03-09`);
    await phone.getByText("Günlük rapor: 9 Mart 2027 Salı").waitFor();
    must(await phone.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "wider than the telephone");
    await picture(phone, "report-phone");
    must(phone.complaints.length === 0, phone.complaints.join("\n"));
  } finally {
    child.kill();
    rmSync(folder, { recursive: true, force: true });
  }
};

tests["maintenance: what is due, an entry, one taken back, and somebody who may only look"] = async (browser) => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const plant = path.join(ROOT, "examples/factory-supply");
  const ago = (days) => new Date(Date.now() - days * 86_400_000).toISOString().slice(0, 10);
  const done = (id, days, ...more) => execFileSync(BINARY, ["service", plant, "--data", folder, id, "--done", "--by", "ada", "--at", ago(days), ...more]);
  done("MV/T1/T/OIL", 400, "--note", "clear, no water");
  done("MV/T2/T/OIL", 100);
  done("UTIL/D2/D/CLEAN", 350);
  const { child, base } = await serve("factory-supply", "--data", folder);
  const other = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const secret = "only for this test";
  execFileSync(BINARY, ["user", "add", other, "vera", "view"], { input: `${secret}\n` });
  let guarded;
  try {
    const page = await open(browser, base, { locale: "en-US" });
    const badge = (text) => page.locator(".due-now", { hasText: text }).waitFor();
    await badge("1 due");
    must(!(await page.locator(".counts").textContent()).includes("due"), "a service stands among the alarms");
    await page.getByRole("link", { name: /^Maintenance/ }).click();
    const row = (id) => page.locator(`tr[data-id="${id}"]`);
    await row("MV/T1/T/OIL").waitFor();
    const order = await page.locator("tbody tr").evaluateAll((rows) => rows.map((r) => r.dataset.id));
    must(order.length === 8 && order[0] === "MV/T1/T/OIL" && order[1] === "UTIL/D2/D/CLEAN", `the order: ${order}`);
    must((await row("UTIL/D2/D/CLEAN").textContent()).includes("soon"), "what comes soon is not told");
    await picture(page, "maintenance");

    // written down with two clicks once the name is known
    await row("MV/T1/T/OIL").getByRole("button").click();
    await page.getByLabel("Your name").fill("ben");
    await page.getByLabel("Note").fill("sample sent");
    must((await page.getByLabel("The counter showed").count()) === 0, "a counter that there is not");
    await picture(page, "maintenance-entering");
    await page.getByRole("button", { name: "Write it down" }).click();
    await row("MV/T1/T/OIL").getByText("not yet due").waitFor();
    await page.locator(".due-now:empty").waitFor({ state: "attached" });
    await row("MV/T2/T/OIL").getByRole("button").click();
    await page.getByRole("button", { name: "Write it down" }).click();
    await row("MV/T2/T/OIL").getByText("ben").waitFor();

    // it was the wrong transformer
    await row("MV/T1/T/OIL").getByText("ben").click();
    await page.getByRole("heading", { name: "Maintenance: MV/T1/T" }).waitFor();
    const entry = page.locator('tr[data-entry="4"]');
    // the heading is there before the server has answered
    await entry.waitFor();
    must((await page.locator("tr[data-entry]").count()) === 2, "not every entry of it");
    await entry.getByRole("button").click();
    await page.getByLabel("Reason").press("Escape");
    must((await page.locator(".asking").count()) === 0, "Escape does not leave it");
    await entry.getByRole("button").click();
    await page.getByRole("button", { name: "Take back" , exact: true }).click();
    await entry.getByText("taken back by ben").waitFor();
    await badge("1 due");
    await picture(page, "maintenance-entries");

    // the faceplate and the journal
    await page.goto(`${base}/#/journal`);
    await page.getByText("entry of a service taken back").waitFor();
    await page.goto(`${base}/#/screen/MV?open=MV/T1/T`);
    await page.locator(".faceplate .upkeep").getByText("Take an oil sample").waitFor();
    await page.locator(".faceplate .upkeep").scrollIntoViewIfNeeded();
    await picture(page, "maintenance-faceplate");

    // on paper there is no button
    await page.goto(`${base}/#/maintenance`);
    await row("MV/T1/T/OIL").waitFor();
    await page.emulateMedia({ media: "print" });
    must((await page.locator("button:visible").count()) === 0, "a button is printed");
    await picture(page, "maintenance-print");
    must(page.complaints.length === 0, page.complaints.join("\n"));

    const phone = await open(browser, `${base}/#/maintenance`, { viewport: { width: 390, height: 844 }, colorScheme: "dark", locale: "tr-TR" });
    await phone.locator("tbody").getByText("Yağ numunesi al").first().waitFor();
    must(await phone.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "wider than the telephone");
    must((await phone.locator("tbody button").first().boundingBox()).x < 300, "the button is out of reach on a telephone");
    await picture(phone, "maintenance-phone");

    // who may only look
    guarded = await serve("factory-supply", "--data", other);
    const looker = await open(browser, `${guarded.base}/#/maintenance`, { locale: "en-US" });
    await looker.getByLabel("Name", { exact: true }).fill("vera");
    await looker.getByLabel("Password").fill(secret);
    await looker.getByRole("button", { name: "Sign in" }).click();
    await looker.locator('tr[data-id="MV/T1/T/OIL"]').waitFor();
    must((await looker.locator("tbody button").count()) === 0, "a viewer may enter");
    const status = await looker.evaluate(async () => (await fetch("/api/services/done", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ service: "MV/T1/T/OIL", by: "ada" }) })).status);
    must(status === 403, `a viewer wrote something down: ${status}`);
  } finally {
    for (const one of [child, guarded?.child]) one?.kill();
    for (const one of [folder, other]) rmSync(one, { recursive: true, force: true });
  }
};

tests["a factory loses a transformer: every screen fits, and the lines follow"] = async (browser) => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const lost = path.join(ROOT, "examples/factory-supply/transformer-lost.scenario");
  const { child, base } = await serve("factory-supply", "--scenario", lost, "--speed", "20", "--period", "0.2", "--data", folder);
  try {
    const page = await open(browser, `${base}/#/screen/LV`, { locale: "tr-TR" });
    const line = (id, kind) => page.locator(`.screen g.flow[data-id="${id}"] .${kind}`).first();
    await page.locator('.screen g[data-id="LV/CQ"]').getByText("açık", { exact: true }).waitFor();
    for (const unit of ["MV", "LV", "PRESS", "UTIL", "PAINT", "BUILD"]) {
      await page.goto(`${base}/#/screen/${unit}`);
      await page.locator(`.screen g[data-id^="${unit}/"] .field`).first().waitFor();
      await page.waitForTimeout(400);
      const wide = await page.locator(".screen").evaluate((host) =>
        [...host.shadowRoot.querySelectorAll("g[data-id]:has(.field)")]
          .filter((g) => {
            const field = g.querySelector(".field").getBBox();
            return [...g.querySelectorAll("text")].some((x) => x.getBBox().x < field.x || x.getBBox().x + x.getBBox().width > field.x + field.width);
          })
          .map((g) => g.dataset.id),
      );
      must(wide.length === 0, `${unit}: wider than their fields: ${wide}`);
      await picture(page, `factory-${unit}`);
    }
    await page.goto(`${base}/#/screen/LV`);
    await line("LV/B1 busbar", "dead").waitFor({ state: "attached", timeout: 30_000 });
    await picture(page, "factory-lost");
    // the coupler closes, and the busbar has its voltage again
    await page.locator('.screen g[data-id="LV/CQ"]').getByText("kapalı").waitFor();
    await line("LV/B1 busbar", "dead").waitFor({ state: "detached" });
    await page.locator('.screen g[data-id="LV/PC"]').getByText(/^-3\d\d,\d kW$/).waitFor();
    await page.emulateMedia({ colorScheme: "dark" });
    await picture(page, "factory-coupled-dark");
    await page.goto(`${base}/#/screen/MV`);
    await page.locator('.screen g[data-id="MV/Q1/TRIP"]').getByText("açtırdı").waitFor();
    await picture(page, "factory-tripped-dark");
    must(page.complaints.length === 0, page.complaints.join("\n"));
  } finally {
    child.removeAllListeners("exit");
    child.kill();
    rmSync(folder, { recursive: true, force: true });
  }
};

tests["signing in and out, and a role that only looks"] = async (browser) => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const secret = "only for this test";
  for (const [name, role] of [["vera", "view"], ["olaf", "operate"]]) {
    execFileSync(BINARY, ["user", "add", folder, name, role], { input: `${secret}\n` });
  }
  const { child, base } = await serve("hydraulic-unit", "--speed", "20", "--period", "0.2", "--data", folder);
  try {
    const page = await open(browser, `${base}/#/alarms`, { locale: "en-US" });
    const row = page.locator('tr[data-id="HPU/PT1/low_low"]');
    const signIn = async (name, password) => {
      await page.getByLabel("Name", { exact: true }).fill(name);
      await page.getByLabel("Password").fill(password);
      await page.getByRole("button", { name: "Sign in" }).click();
    };
    await signIn("vera", "wrong");
    await page.getByText("The name or the password is wrong.").waitFor();
    must((await page.locator("nav a").count()) === 0, "the plant is shown before the door");
    must((await page.locator("header .count").count()) === 0, "it says 0 alarms before anybody may know");
    await picture(page, "sign-in");
    await signIn("vera", secret);
    await row.waitFor();
    must((await row.locator("button,select").count()) === 0, "a viewer has buttons");
    await page.getByRole("button", { name: "Sign out" }).click();
    await signIn("olaf", secret);
    must((await page.getByLabel("Your name").count()) === 0, "the name is asked for again");
    await row.getByRole("button", { name: "Acknowledge" }).click();
    await page.locator('tr.gone[data-id="HPU/PT1/low_low"]').waitFor();
    await page.locator(".tabs").getByText("Journal").click();
    await page.getByText("wrong password").waitFor();
    await page.locator("tr", { hasText: "acknowledged" }).getByText("olaf").waitFor();
    // taken away while the page is open
    execFileSync(BINARY, ["user", "remove", folder, "olaf"]);
    await page.getByRole("button", { name: "Sign in" }).waitFor();
    const other = page.complaints.filter((c) => !/401|ERR_/.test(c));
    must(other.length === 0, other.join("\n"));
  } finally {
    child.removeAllListeners("exit");
    child.kill();
    rmSync(folder, { recursive: true, force: true });
  }
};

tests["changed plant: every open page shows the new one"] = async (browser) => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-"));
  const { child, base } = await serve("hydraulic-unit", "--data", path.join(folder, "data"));
  try {
    const text = readFileSync(path.join(ROOT, "examples/hydraulic-unit/plant.plant"), "utf8");
    const apply = (...what) =>
      execFileSync(BINARY, ["apply", ...what, "--server", base, "--user", "ada", "--reason", "test", "--yes"]);
    const unit = '\nunit EXTRA "Spare tank"\n  tank T9 "Spare tank"\n  measure level LT9 on T9 range 0..100 %\nsource modbus tcp "10.0.0.5:502"\n  EXTRA/LT9 input 90 u16 scale 0.1\n';
    writeFileSync(path.join(folder, "more.plant"), text + unit);
    const page = await open(browser, base, { locale: "en-US" });
    must((await page.getByText("Revision").count()) === 0, "a revision without a change");
    apply(path.join(folder, "more.plant"));
    // nobody has touched the page
    await page.getByText("Revision 2").waitFor();
    await page.locator("nav").getByText("Spare tank").click();
    await page.waitForSelector('.screen svg[data-screen="EXTRA"]');
    await page.locator('.screen [data-id="EXTRA/LT9"]').getByText("50.0").waitFor();
    await picture(page, "changed-plant");
    // the screen that is looked at is taken away
    apply("--back");
    await page.getByText("Revision 3").waitFor();
    await page.getByText("There is no such screen.").waitFor();
    await page.getByText("connected", { exact: true }).waitFor();
    await page.goto(`${base}/#/journal`);
    await page.getByText("changed the plant: revision 3").waitFor();
    await picture(page, "changed-plant-journal");
    await page.locator("header").getByText("Revision 3").click();
    const second = page.locator("tr", { hasText: "ada" }).last();
    await second.getByText("What was different").click();
    await second.getByText("+ unit EXTRA").waitFor();
    await picture(page, "revisions");
    must(page.complaints.length === 0, page.complaints.join("\n"));
  } finally {
    child.removeAllListeners("exit");
    child.kill();
    rmSync(folder, { recursive: true, force: true });
  }
};

tests["playground"] = async (browser) => {
  const folder = path.join(ROOT, "target/playground");
  const kinds = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm" };
  const server = http.createServer((ask, answer) => {
    // in a folder of its own, as it may be anywhere
    const name = path.normalize(new URL(ask.url, "http://x").pathname.replace(/^\/any\/place\//, "")) || "";
    const file = path.join(folder, name === "." || name === "" ? "index.html" : name);
    if (!file.startsWith(folder) || !existsSync(file)) return answer.writeHead(404).end();
    answer.writeHead(200, { "Content-Type": kinds[path.extname(file)] ?? "text/plain; charset=utf-8" }).end(readFileSync(file));
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, locale: "en-GB" });
    page.setDefaultTimeout(10_000);
    const complaints = [];
    page.on("console", (m) => ["error", "warning"].includes(m.type()) && !m.text().includes("too slow") && complaints.push(`${m.text()} (${m.location().url}:${m.location().lineNumber})`));
    page.on("pageerror", (e) => complaints.push(`${e} ${e.stack}`));
    await page.goto(`http://127.0.0.1:${server.address().port}/any/place/`);
    await page.getByText("No mistakes.").waitFor();
    await page.locator(".screen svg g[data-id]:not(.flow)").first().waitFor();
    // a mistake is told with its place, and the plant before it goes on
    const area = page.getByLabel("Text of the plant");
    const good = await area.inputValue();
    await area.fill(good.replace("800 l", "800l"));
    const line = good.slice(0, good.indexOf("800 l")).split("\n").length;
    const mistake = page.getByRole("button", { name: new RegExp(`^${line}:\\d+ P\\d+`) });
    await mistake.waitFor();
    await page.getByText("this is the plant before it").waitFor();
    must((await page.locator(".screen svg g[data-id]").count()) > 0, "the plant is gone");
    await mistake.click();
    const marked = await area.evaluate((a) => a.value.slice(a.selectionStart, a.selectionEnd));
    must(marked.includes("800l"), `another line is marked: ${marked}`);
    await picture(page, "playground-mistake");
    await area.fill(good);
    await page.getByText("No mistakes.").waitFor();
    // a pump trips
    await page.getByLabel("Equipment").selectOption("HPU/P1");
    await page.getByRole("button", { name: "Fault", exact: true }).click();
    await page.locator(".alarms .high, .alarms .urgent").first().waitFor();
    await page.locator(".events").getByText("HPU/RUN1/fault raised").waitFor();
    await picture(page, "playground-alarm");
    // time passes, faster when asked
    await page.getByLabel("Speed").selectOption("60");
    await page.waitForFunction(() => Number(document.querySelector(".clock").textContent.match(/\d+/)[0]) > 90);
    await page.getByRole("button", { name: "Pause" }).click();
    await page.getByRole("button", { name: "Start again" }).click();
    // at rest: no pressure yet, and the fault is gone
    await page.locator(".clock").getByText("Time: 0 s").waitFor();
    await page.locator(".alarms").getByText("RUN1").waitFor({ state: "detached" });
    for (const [name, screen] of [["factory-supply", "LV"], ["solar-small", "PV"], ["well-field", "WF"], ["pump-station", "PS"]]) {
      await page.getByLabel("Example").selectOption(name);
      await page.getByLabel("Screen").locator("option", { hasText: screen }).first().waitFor({ state: "attached" });
    }
    // ten thousand pump lines are too much; the page says so and goes on with the plant before
    const small = await area.inputValue();
    const large = small.replace("use PUMP x 3 as L step address 10", "use PUMP x 10000 as L").replace(/  source modbus[^]*?\n\n/, "\n");
    await area.fill(large);
    await page.getByText("too much for the playground").waitFor({ timeout: 40_000 });
    must((await page.getByLabel("Screen").locator("option").count()) < 10, "not the plant before");
    await area.fill(small);
    must((await page.locator(".legend").count()) === 0, "a hydraulic unit has electrical lines");
    await page.getByLabel("Language").selectOption("tr");
    await page.getByText("Hata yok.").waitFor();
    await page.getByLabel("Renkler").selectOption("dark");
    must((await page.getAttribute(".screen", "data-theme")) === "dark", "the screen stays light");
    await page.getByText("Zaman: 0 s").waitFor();
    await picture(page, "playground-dark-tr");
    await page.setViewportSize({ width: 390, height: 800 });
    must(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "wider than a telephone");
    must(complaints.length === 0, complaints.join("\n"));
  } finally {
    server.close();
  }
};

tests["past: from the journal through an incident and back to now"] = async (browser) => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "stationowl-browser-"));
  const began = Number(execFileSync("cargo", ["run", "-q", "-p", "stationowl-runtime", "--example", "incident", "--", path.join(ROOT, "examples/hydraulic-unit"), folder, "HPU/LT1", "5"], { cwd: ROOT }));
  const fell = began + 600_000;
  const { child, base } = await serve("hydraulic-unit", "--period", "0.2", "--data", folder);
  const level = (page) => page.evaluate(() => document.querySelector(".screen").shadowRoot.querySelector('g[data-id="HPU/LT1"] .value').textContent);
  const shows = (page, at, text) =>
    page.waitForFunction(([at, text]) => {
      const clock = document.querySelector(".then-head time");
      const value = document.querySelector(".then:not([aria-busy]) .screen")?.shadowRoot.querySelector('g[data-id="HPU/LT1"] .value');
      return Date.parse(clock?.dateTime) === at && value?.textContent === text;
    }, [at, text]);
  try {
    const page = await open(browser, `${base}/#/journal`, { locale: "en-US" });
    const posted = [];
    page.on("request", (r) => r.method() !== "GET" && posted.push(r.url()));
    await page.getByLabel("Find in text or place").fill("HPU/LT1");
    // the present has events of its own, the oldest is the one of then
    const raised = page.locator("tbody tr", { hasText: "raised" }).last();
    await page.waitForFunction(() => [...document.querySelectorAll("tbody tr")].every((r) => r.textContent.includes("HPU/LT1")));
    await raised.locator("a.when").click();
    await shows(page, fell, "5.0 %");
    must(page.url().includes("#/past/HPU?at="), page.url());
    const now = page.getByRole("link", { name: "Back to now" });
    await page.locator('.screen g.marked[data-id="HPU/LT1"]').waitFor();
    await page.locator(".alarms-then").getByText(/\+|oil/i).first().waitFor();
    must((await page.locator("body.replay").count()) === 1 && (await page.title()).startsWith("Past"), "nothing says that it is over");
    must((await page.locator(".counts").textContent()).startsWith("now:"), "the alarms of now are not told apart");
    must((await page.locator(".marks span").count()) >= 2, "no alarm on the line of time");
    await picture(page, "past");

    // ten seconds before nothing had happened; the address goes along
    await page.getByRole("button", { name: "10 seconds back" }).click();
    await shows(page, fell - 10_000, "65.0 %");
    must((await page.locator(".alarms-then").textContent()) === "no alarm was on", "an alarm before it came");
    await page.waitForFunction((at) => location.hash.includes(`at=${at}`), fell - 10_000);
    await page.reload();
    await shows(page, fell - 10_000, "65.0 %");
    await page.getByRole("button", { name: "The next alarm" }).click();
    await shows(page, fell, "5.0 %");
    await page.getByRole("button", { name: "The next alarm" }).click();
    await page.getByRole("button", { name: "The alarm before" }).click();
    await shows(page, fell, "5.0 %");

    // the faceplate is of then too: no command, no present value, a trend that ends there
    const asked = [];
    page.on("request", (r) => asked.push(r.url()));
    await page.locator('.screen g.symbol[data-id="HPU/T1"]').click();
    const plate = page.locator(".faceplate");
    await plate.locator(".now strong", { hasText: "5.0 %" }).waitFor();
    await plate.locator(".chart .trend").first().waitFor();
    const trends = asked.filter((a) => a.includes("/api/history"));
    must(trends.length > 0 && trends.every((a) => a.includes(`&to=${fell}&`)), `the trend does not end then: ${trends}`);
    must(!asked.some((a) => a.includes("/api/values")), "asks for the values of now");
    must((await page.locator("button", { hasText: /Acknowledge|Shelve/ }).count()) === 0, "something can be acknowledged");
    await picture(page, "past-faceplate");
    await page.keyboard.press("Escape");
    await plate.waitFor({ state: "detached" });

    // played: the oil is back after five minutes
    await page.getByLabel("Speed").selectOption("600");
    await page.getByRole("button", { name: "Play" }).click();
    await page.waitForFunction(() => parseFloat(document.querySelector(".screen").shadowRoot.querySelector('g[data-id="HPU/LT1"] .value').textContent) >= 60);
    // the half hour is over, and nobody was looking until the present
    await page.getByText("Nobody was looking").waitFor();
    must(!/read yet|%/.test(await page.locator(".cards strong").allTextContents().then((all) => all.join())), "a value where nobody was looking");
    must(!(await page.locator(".alarms-then").textContent()).includes("no alarm"), "nobody knows whether an alarm was on");
    await picture(page, "past-nobody");
    await page.getByText("This is the present.").waitFor();
    await page.getByRole("button", { name: "Play" }).waitFor();

    // by keyboard on the line of time, and a date that has no record
    const line = page.getByRole("slider", { name: "Line of time" });
    const field = page.getByLabel("Date and time");
    const local = (at) => new Date(at - new Date(at).getTimezoneOffset() * 60_000).toISOString().slice(0, 19).replace(/:00$/, "");
    await field.fill(local(fell));
    await field.press("Enter");
    await shows(page, fell, "5.0 %");
    await line.press("ArrowLeft");
    await shows(page, fell - 10_000, "65.0 %");
    const box = await line.boundingBox();
    await page.mouse.click(box.x + box.width / 2 + 60, box.y + 30);
    await page.waitForFunction((at) => Date.parse(document.querySelector(".then-head time").dateTime) > at, fell);
    must((await level(page)) === "5.0 %", "a click on the line of time leads elsewhere");
    page.complaints.length = 0;
    await field.fill("2020-01-01T00:00:30");
    await page.getByRole("button", { name: "Go", exact: true }).click();
    await page.getByText("Nothing is recorded of this time.").waitFor();
    must(!(await page.locator(".stage").isVisible()), "values beside a time of which nothing is known");
    await page.getByRole("button", { name: "The record begins on" }).click();
    await shows(page, began, "60.0 %");
    // the browser tells of the refusal
    page.complaints = page.complaints.filter((c) => !/400|replay/.test(c));

    await now.click();
    await page.locator("body:not(.replay) .screen").waitFor();
    must((await page.locator(".then, .then-head").count()) === 0, "the past is still there");

    // from a place in a trend
    await page.goto(`${base}/#/trend?tags=HPU/LT1&seconds=1800&to=${began + 1_800_000}`);
    await page.locator(".plots .trend").first().waitFor();
    await page.waitForFunction(() => document.querySelector(".plots .trend")?.getBBox().width > 100);
    const chart = await page.locator(".plots .chart svg").first().boundingBox();
    await page.mouse.click(chart.x + 58 + (chart.width - 68) * 0.4, chart.y + 80);
    await page.getByRole("link", { name: "On the screen then" }).click();
    await page.locator("body.replay .alarms-then a").first().waitFor();
    must((await level(page)) === "5.0 %", "the trend leads elsewhere");
    must(posted.length === 0, `something was sent: ${posted}`);
    must(page.complaints.length === 0, page.complaints.join("\n"));

    const phone = await open(browser, `${base}/#/past/HPU?at=${fell}`, { viewport: { width: 390, height: 844 }, colorScheme: "dark", locale: "tr-TR" });
    await phone.getByRole("link", { name: "Şimdiye dön" }).waitFor();
    await shows(phone, fell, await level(phone));
    must(await phone.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "wider than the telephone");
    await picture(phone, "past-phone");
    must(phone.complaints.length === 0, phone.complaints.join("\n"));
  } finally {
    child.removeAllListeners("exit");
    child.kill();
    rmSync(folder, { recursive: true, force: true });
  }
};

(async () => {
  let failed = 0;
  // each with its own server and browser, so some at the same time: a page that gets no processor
  // for ten seconds looks as if it did not work
  const waiting = Object.entries(tests).filter(([name]) => name.includes(process.env.ONLY ?? ""));
  const count = waiting.length;
  const some = async () => {
    for (let next = waiting.shift(); next; next = waiting.shift()) {
      const [name, test] = next;
      const slow = new Promise((_, reject) => setTimeout(() => reject(new Error("took too long")), 90_000).unref());
      // its own browser too: in Firefox the pages of one browser share the mouse
      const browser = await playwright[BROWSER].launch();
      try {
        await Promise.race([test(browser), slow]);
        console.log(`ok ${name}`);
      } catch (error) {
        failed += 1;
        console.log(`FAILED ${name}\n${error.stack}`);
      } finally {
        await browser.close();
      }
    }
  };
  await Promise.all(Array.from({ length: AT_ONCE }, some));
  console.log(`browser tests, ${BROWSER}: ${count - failed} passed, ${failed} failed`);
  process.exit(failed > 0 ? 1 : 0);
})();
