// Measures what four cards with a script cost beside the same cards written as files, in the page and in the worker, and four that draw.
//   node tools/measure/scripts.mjs    in about a minute: npm run build before it
// Let nothing else run beside it.
import { readFileSync } from "node:fs";
import { chromium } from "@playwright/test";
import { madeUpDisplay } from "../../tests/e2e/made-up-display.mjs";
import { opened, pause, traced } from "./page.mjs";

const [SETTLE, MEASURED] = [1500, 5000];
const MAP = "crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.everything/widgets/memory-map";
const NAMES = ["a", "b", "c", "d"];
const view = (name, note) => ({
  col: [
    { heading: `Value ${name}`, note },
    { number: name },
    { bar: name },
    { row: [{ text: "Now" }, { text: `{${name}} of 100`, align: "end" }] },
  ],
});
/** The same card twice. What the script works out itself is the note, so each change of its value runs it. */
const file = (name) => ({ format: 1, title: name, icon: "cpu", reads: [name], view: view(name, `{${name}|int}`) });
const scripted = (name) => ({ format: 1, title: name, icon: "cpu", reads: [name], script: "view.js" });
const source = (name) =>
  `export const view = (w) => (${JSON.stringify(view(name, "NOTE")).replace('"NOTE"', `String(Math.round(w.get("${name}")))`)});`;
const map = JSON.parse(readFileSync(`${MAP}/widget.json`, "utf8"));
const draws = readFileSync(`${MAP}/view.js`, "utf8");
const fields = { name: { type: "text" }, memory: { unit: "iB" }, cpu: { unit: "%" } };

const KINDS = {
  files: [file],
  scripts: [scripted, source],
  "treemaps of 12": [() => map, () => draws],
};
const byName = (make) => Object.fromEntries(NAMES.map((name) => [`mine/${name}`, make(name)]));
const valuesAt = (i) => ({
  ...Object.fromEntries(NAMES.map((name, at) => [name, 50 + 40 * Math.sin(i / 3 + at)])),
  programs: Array.from({ length: 12 }, (_, at) => ({
    name: `Example ${at}`,
    memory: (4 + at + Math.sin(i + at)) * 2 ** 28,
    cpu: 50 + 40 * Math.sin(i / 2 + at),
  })),
});

const browser = await chromium.launch();
try {
  console.log("cards".padEnd(26) + ["page ms/s", "script", "worker ms/s"].map((one) => one.padStart(13)).join(""));
  for (const [kind, [widget, code]] of Object.entries(KINDS)) {
    const known = { ...Object.fromEntries(NAMES.map((name) => [name, { min: 0, max: 100, unit: "%" }])) };
    known.programs = { type: "list", key: "name", fields };
    const display = await madeUpDisplay({
      screen: {
        format: 1,
        title: "Four",
        size: { width: 1920, height: 550 },
        grid: { columns: 4, rows: 1 },
        theme: "sidegrid/classic",
        pages: [
          { id: "one", title: "One", cards: NAMES.map((id, i) => ({ id, widget: `mine/${id}`, at: [i, 0, 1, 1] })) },
        ],
      },
      widgets: byName(widget),
      scripts: code ? byName(code) : {},
      known,
      values: valuesAt(0),
    });
    const { context, page, metrics } = await opened(browser, display.address, { first: ".card .text" });
    for (const each of [1, 10]) {
      let i = 0;
      const beat = setInterval(() => display.set(valuesAt(++i)), 1000 / each);
      await pause(SETTLE);
      const before = await metrics();
      await pause(MEASURED);
      const after = await metrics();
      const worker = await traced(browser, page, "DedicatedWorker", MEASURED);
      clearInterval(beat);
      const cost = (name) => ((after[name] - before[name]) / MEASURED) * 1e6;
      const all = [cost("TaskDuration"), cost("ScriptDuration"), worker];
      console.log(`${kind}, ${each} a second`.padEnd(26) + all.map((one) => one.toFixed(1).padStart(13)).join(""));
    }
    if ((await page.locator(".trouble").count()) > 0)
      throw new Error(await page.locator(".trouble").first().textContent());
    await context.close();
    await display.remove();
  }
} finally {
  await browser.close();
}
