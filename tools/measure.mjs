// Measures the display's page: what a heavy and a light page cost while nobody touches them, how long another theme takes, how often a page
// is laid out, and what has to stay flat. All values are made up. It says numbers and never fails for one.
//   node tools/measure.mjs                     this version, in about two minutes
//   node tools/measure.mjs --before <folder>   and version 1 from that folder, in turns with it
//   node tools/measure.mjs --turns 1           once, for a quick look: the middle of three is what counts
// Let nothing else run beside it.
import { execSync } from "node:child_process";
import { cpus } from "node:os";
import { parseArgs } from "node:util";
import { chromium } from "@playwright/test";
import { startBefore } from "./measure/before.mjs";
import { changes, layouts } from "./measure/counts.mjs";
import { startNow } from "./measure/now.mjs";
import { idle, middles, themes } from "./measure/page.mjs";

const { values: asked } = parseArgs({
  options: { before: { type: "string" }, turns: { type: "string", default: "3" } },
});
const TIMES = 8;

const shown = (value) => (value === undefined ? "" : Number(value).toFixed(value < 100 ? 1 : 0));
/** A table with a column for each version. */
function table(title, columns) {
  const names = [...new Set(columns.flatMap(([, all]) => Object.keys(all)))];
  console.log(`\n${title.padEnd(26)}${columns.map(([name]) => name.padStart(12)).join("")}`);
  for (const name of names)
    console.log(`  ${name.padEnd(24)}${columns.map(([, all]) => shown(all[name]).padStart(12)).join("")}`);
}

execSync("npm run build --silent", { stdio: "inherit" });
const browser = await chromium.launch();
const running = {};
try {
  if (asked.before) running["1.x"] = await startBefore(asked.before);
  running["2.0"] = await startNow(browser);
  console.log(`Chromium ${browser.version()}, ${cpus()[0].model.trim()}, ${asked.turns} turns`);
  const runs = {};
  // In turns, so whatever else the PC does falls on both.
  for (let turn = 0; turn < Number(asked.turns); turn++)
    for (const page of ["heavy", "light"])
      for (const [name, from] of Object.entries(running)) {
        runs[page] ??= {};
        runs[page][name] ??= [];
        runs[page][name].push(await idle(browser, from.addresses[page], from));
      }
  for (const [page, all] of Object.entries(runs))
    table(
      `${page} page`,
      Object.entries(all).map(([name, each]) => [name, middles(each)]),
    );
  const took = [];
  for (const [name, from] of Object.entries(running))
    took.push([name, await themes(browser, from.addresses.heavy, from, TIMES)]);
  table("PC made 4 times slower", took);
  console.log(`  ${running["2.0"].theme.only}`);
  table("layouts", [["2.0", await layouts(browser, running["2.0"])]]);
  const { before, after, meters } = await changes(browser, running["2.0"].first);
  table("600 changes", [
    ["before", before],
    ["after", after],
  ]);
  table("8 meters at 20/s", [["2.0", meters]]);
} finally {
  await browser.close();
  for (const one of Object.values(running)) await one.stop();
}
