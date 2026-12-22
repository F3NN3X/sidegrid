// Measures what the effects of a theme cost on a heavy page, in the page and in their worker, at full speed and with the PC made slower.
//   node tools/measure/effects.mjs            in about two minutes, once for each: npm run build before it
//   node tools/measure/effects.mjs --alone    without the rail and the island, to see what those cost
// Let nothing else run beside it.
import { cpSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { chromium } from "@playwright/test";
import { madeUpPc } from "../../tests/e2e/made-up.mjs";
import { AROUND, FIRST, HEAVY, moving } from "./now.mjs";
import { opened, pause } from "./page.mjs";

const [SETTLE, MEASURED] = [3000, 5000];
const SLOWER = 4;
const around = process.argv.includes("--alone") ? {} : AROUND;
const FIXTURES = "crates/sidegrid-formats/tests/fixtures/packages";

/** Milliseconds of work a second in the threads with this name, from a trace. */
async function traced(browser, page, name) {
  await browser.startTracing(page, { categories: ["__metadata", "disabled-by-default-devtools.timeline"] });
  await pause(MEASURED);
  const { traceEvents: all } = JSON.parse(String(await browser.stopTracing()));
  const threads = new Set(
    all
      .filter((one) => one.name === "thread_name" && one.args.name.includes(name))
      .map((one) => `${one.pid} ${one.tid}`),
  );
  // By this name alone: the browser writes each task down under another one too.
  const tasks = all.filter((one) => one.ph === "X" && one.name === "RunTask" && threads.has(`${one.pid} ${one.tid}`));
  return tasks.reduce((sum, { dur = 0 }) => sum + dur, 0) / MEASURED;
}

const pc = await madeUpPc(moving());
const browser = await chromium.launch();
try {
  const themes = join(pc.server.folder, "mine/themes");
  for (const name of ["cyberspec", "anime"])
    for (const kind of ["", "-plain"]) {
      const folder = join(themes, name + kind);
      cpSync(join(FIXTURES, `f3nn3x.${name}/themes/${name}`), folder, { recursive: true });
      if (!kind) continue;
      const { effects: _, ...theme } = JSON.parse(readFileSync(join(folder, "theme.json"), "utf8"));
      writeFileSync(join(folder, "theme.json"), JSON.stringify(theme));
      rmSync(join(folder, "effects"), { recursive: true });
    }
  await pc.start();
  console.log(
    "theme".padEnd(18) + ["page ms/s", "script", "worker ms/s", "MB"].map((one) => one.padStart(13)).join(""),
  );
  for (const theme of ["cyberspec-plain", "cyberspec", "anime-plain", "anime"]) {
    const screen = {
      format: 1,
      title: theme,
      size: { width: 1920, height: 550 },
      grid: { columns: 12, rows: 6, gap: 8, pad: 8 },
      theme: `mine/${theme}`,
      ...around,
      pages: [{ id: "cards", title: theme, cards: HEAVY }],
    };
    await pc.ask("PUT", `api/files/screens/${theme}`, screen, { "if-none-match": "*" });
    const { context, page, devtools, metrics } = await opened(browser, pc.server.display(), { first: "h1" });
    await pc.letIn(await page.locator("h1").textContent(), theme, `mine/${theme}`);
    await page.locator(FIRST).waitFor();
    for (const rate of [1, SLOWER]) {
      await devtools.send("Emulation.setCPUThrottlingRate", { rate });
      await pause(SETTLE);
      const before = await metrics();
      await pause(MEASURED);
      const after = await metrics();
      const each = (name) => ((after[name] - before[name]) / MEASURED) * 1e6;
      const worker = await traced(browser, page, "DedicatedWorker");
      const all = [each("TaskDuration"), each("ScriptDuration"), worker, after.JSHeapUsedSize / 1024 / 1024];
      const name = rate === 1 ? theme : "  4 times slower";
      console.log(name.padEnd(18) + all.map((one) => one.toFixed(1).padStart(13)).join(""));
    }
    await context.close();
  }
} finally {
  await browser.close();
  await pc.remove();
}
