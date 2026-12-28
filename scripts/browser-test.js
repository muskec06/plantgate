// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// Opens the page of every example in a browser, against the built-in simulator.
// Needs `cargo build` first and Playwright with Chromium.
//   node scripts/browser-test.js [folder for pictures]
"use strict";
const { spawn } = require("node:child_process");
const { readdirSync } = require("node:fs");
const path = require("node:path");
const { chromium } = require("playwright");

const ROOT = path.join(__dirname, "..");
const PICTURES = process.argv[2];

function must(condition, message) {
  if (!condition) throw new Error(message);
}

/** Starts `plantgate serve` and returns the process and its address. */
function serve(example, ...args) {
  const binary = path.join(ROOT, "target/debug/plantgate");
  const child = spawn(binary, ["serve", `examples/${example}`, "--simulate", ...(args.includes("--port") ? [] : ["--port", "0"]), ...args], { cwd: ROOT });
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
  page.setDefaultTimeout(10_000);
  page.complaints = [];
  page.on("console", (m) => m.type() === "error" && page.complaints.push(m.text()));
  page.on("pageerror", (e) => page.complaints.push(String(e)));
  await page.goto(base);
  await page.waitForSelector(".screen");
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
    const list = (root) => [...root.querySelectorAll("g[data-id]")].map((g) => g.outerHTML);
    const live = list(document.querySelector(".screen").shadowRoot);
    // nodes of one document, so that both are written in the same way
    const drawn = new DOMParser().parseFromString(text, "image/svg+xml").documentElement;
    return { live, fresh: list(document.importNode(drawn, true)) };
  }, fresh);
}

tests["live screen: a pump fails, the server goes and comes back"] = async (browser) => {
  const scenario = "examples/hydraulic-unit/pump-fault.scenario";
  let { child, base } = await serve("hydraulic-unit", "--scenario", scenario, "--speed", "60", "--period", "0.2");
  try {
    const page = await open(browser, `${base}/#/screen/HPU`, { locale: "en-US" });
    await page.evaluate(() => (window.untouched = true));
    const field = page.locator('.screen g[data-id="HPU/RUN1"]');
    // running at first, the fault comes after 300 s: 5 s here
    await field.getByText("running").waitFor();
    await page.locator('.screen g.symbol.on[data-id="HPU/P1"]').waitFor();
    await field.getByText("fault").waitFor();
    await field.locator(".alarm.high").waitFor({ state: "attached" });
    await page.locator('.screen g.symbol.off[data-id="HPU/P1"]').waitFor();
    await page.locator(".count.high.some").waitFor();
    await picture(page, "live-fault");
    // what has been patched together is what the server would draw now
    let same = false;
    for (let i = 0; i < 50 && !same; i++) {
      const { live, fresh } = await groups(page, base, "HPU");
      must(live.length === fresh.length && live.length > 20, `${live.length} and ${fresh.length} groups`);
      same = live.join("\n") === fresh.join("\n");
    }
    must(same, "the live screen is never what the server draws");

    child.removeAllListeners("exit");
    child.kill();
    await page.getByText("no connection").waitFor();
    must(await page.locator(".view.old").count(), "old values look like new ones");
    await picture(page, "live-lost");
    ({ child } = await serve("hydraulic-unit", "--port", new URL(base).port));
    await page.getByText("connected", { exact: true }).waitFor();
    await field.getByText("running").waitFor();
    must(await page.evaluate(() => window.untouched), "the page was loaded again");
    const unexpected = page.complaints.filter((c) => !c.includes("ERR_"));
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

(async () => {
  const browser = await chromium.launch();
  let failed = 0;
  // each with its own server and pages, so all at the same time
  await Promise.all(
    Object.entries(tests).map(async ([name, test]) => {
      const slow = new Promise((_, reject) => setTimeout(() => reject(new Error("took too long")), 60_000).unref());
      try {
        await Promise.race([test(browser), slow]);
        console.log(`ok ${name}`);
      } catch (error) {
        failed += 1;
        console.log(`FAILED ${name}\n${error.stack}`);
      }
    }),
  );
  await browser.close();
  console.log(`browser tests: ${Object.keys(tests).length - failed} passed, ${failed} failed`);
  process.exit(failed > 0 ? 1 : 0);
})();
