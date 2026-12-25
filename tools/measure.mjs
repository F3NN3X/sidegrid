// Measures the display's page: what a heavy and a light page cost while nobody touches them, how long another theme takes, how often a page
// is laid out, and what has to stay flat. The pages wear whole themes, Anime and Cyberspec, at the speed of this PC and at a quarter of it.
// All values are made up. It says numbers and never fails for one. How each page looked is in target/measured: look before you believe.
//   node tools/measure.mjs                     this version, in about eight minutes
//   node tools/measure.mjs --before <folder>   and version 1 from that folder, in turns with it: about sixteen
//   node tools/measure.mjs --turns 1           once, for a quick look: the middle of three is what counts
//   node tools/measure.mjs --seconds 4         a shorter look at each page than ten seconds
// Let nothing else run beside it.
import { execSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { cpus } from "node:os";
import { parseArgs } from "node:util";
import { chromium } from "@playwright/test";
import { startBefore } from "./measure/before.mjs";
import { changes, layouts } from "./measure/counts.mjs";
import { startNow } from "./measure/now.mjs";
import { idle, middles, SPEEDS, themes } from "./measure/page.mjs";

const { values: asked } = parseArgs({
  options: {
    before: { type: "string" },
    turns: { type: "string", default: "3" },
    seconds: { type: "string", default: "10" },
  },
});
/** The same two in both versions, and how often each is put on. */
const [THEMES, TIMES] = [["anime", "cyberspec"], 4];
const PICTURES = "target/measured";
const speed = (at) => (SPEEDS[at] === 1 ? "" : `, ${SPEEDS[at]} times slower`);

const shown = (value) => (value === undefined ? "" : Number(value).toFixed(value < 100 ? 1 : 0));
/** A table with a column for each version. */
function table(title, columns) {
  const names = [...new Set(columns.flatMap(([, all]) => Object.keys(all)))];
  console.log(`\n${title.padEnd(36)}${columns.map(([name]) => name.padStart(12)).join("")}`);
  for (const name of names)
    console.log(`  ${name.padEnd(34)}${columns.map(([, all]) => shown(all[name]).padStart(12)).join("")}`);
}

execSync("npm run build --silent", { stdio: "inherit" });
const browser = await chromium.launch();
const running = {};
try {
  if (asked.before) running["InfoPanel Studio"] = await startBefore(asked.before);
  running.Sidegrid = await startNow(browser);
  console.log(`Chromium ${browser.version()}, ${cpus()[0].model.trim()}, ${asked.turns} turns`);
  if (asked.before)
    console.log(
      [
        "The pages are not the same. InfoPanel Studio has its own widgets and its themes' effects; Sidegrid has the widgets nearest to those, and a rail",
        "and an island of its own. The light page is a clock and two numbers in both.",
        "First widget: in InfoPanel Studio the first card is in the page, before its theme is on it; in Sidegrid all cards have their sizes, in their theme.",
        "Another theme: from asking for it until all cards wear it and a frame is drawn, in both.",
      ].join("\n"),
    );
  mkdirSync(PICTURES, { recursive: true });
  const [runs, took] = [{}, {}];
  // In turns, so whatever else the PC does falls on both.
  for (let turn = 0; turn < Number(asked.turns); turn++) {
    for (const theme of THEMES) {
      for (const from of Object.values(running)) await from.wear(theme);
      for (const page of ["heavy", "light"])
        for (const [name, from] of Object.entries(running)) {
          const picture = `${PICTURES}/${page}-${theme}-${name}.png`;
          const all = await idle(browser, from.addresses[page], from, theme, {
            seconds: Number(asked.seconds),
            picture,
          });
          all.forEach((one, at) => {
            const title = `${page}, ${theme}${speed(at)}`;
            runs[title] ??= {};
            runs[title][name] ??= [];
            runs[title][name].push(one);
          });
        }
    }
    for (const [name, from] of Object.entries(running)) {
      await from.wear(THEMES[0]);
      const all = await themes(browser, from.addresses.heavy, from, THEMES, TIMES);
      all.forEach((one, at) => {
        const title = `another theme${speed(at)}`;
        took[title] ??= {};
        took[title][name] ??= [];
        took[title][name].push(one);
      });
    }
  }
  for (const [title, all] of [...Object.entries(runs), ...Object.entries(took)])
    table(
      title,
      Object.entries(all).map(([name, each]) => [name, middles(each)]),
    );
  table("layouts", [["Sidegrid", await layouts(browser, running.Sidegrid)]]);
  const { before, after, meters } = await changes(browser, running.Sidegrid.first);
  table("600 changes", [
    ["before", before],
    ["after", after],
  ]);
  table("8 meters at 20/s", [["Sidegrid", meters]]);
} finally {
  await browser.close();
  for (const one of Object.values(running)) await one.stop();
}
