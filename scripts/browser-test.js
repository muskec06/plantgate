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
  const child = spawn(binary, ["serve", `examples/${example}`, "--simulate", "--port", "0", ...args], { cwd: ROOT });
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
