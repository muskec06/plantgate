// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// Makes docs/images/page.png, the picture of the page in the README: the hydraulic unit in the
// simulator after its main pump has failed. Needs `cargo build` and Playwright with Chromium.
// Not part of the check, because letters look different on every computer.
//   node scripts/page-picture.js
"use strict";
const { spawn } = require("node:child_process");
const path = require("node:path");
const { chromium } = require("playwright");

const ROOT = path.join(__dirname, "..");
const UNIT = "examples/hydraulic-unit";

(async () => {
  const args = ["serve", UNIT, "--simulate", "--port", "0", "--scenario", `${UNIT}/pump-fault.scenario`, "--speed", "20", "--period", "0.5"];
  const child = spawn(path.join(ROOT, "target/debug/stationowl"), args, { cwd: ROOT, stdio: ["ignore", "pipe", "inherit"] });
  const browser = await chromium.launch();
  try {
    const base = await new Promise((resolve, reject) => {
      child.on("error", reject);
      child.on("exit", (code) => reject(new Error(`the server ended with ${code}`)));
      child.stdout.once("data", (text) => resolve(String(text).split(" ")[0]));
    });
    const page = await browser.newPage({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1.5, locale: "en-US", colorScheme: "light" });
    await page.goto(`${base}/#/screen/HPU`);
    // the main pump has failed and the second one runs
    await page.locator('.screen g[data-id="HPU/RUN1"]').getByText("fault").waitFor({ timeout: 40_000 });
    await page.locator('.screen g[data-id="HPU/RUN2"]').getByText("running").waitFor({ timeout: 40_000 });
    await page.waitForTimeout(1500);
    await page.screenshot({ path: path.join(ROOT, "docs/images/page.png") });
    console.log("page picture: written");
  } finally {
    child.removeAllListeners("exit");
    child.kill();
    await browser.close();
  }
})();
