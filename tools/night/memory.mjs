// A server and a display for two hours with values that keep changing. Memory at the end is no more than it was early on, plus a margin.
//   node tools/night/memory.mjs                 two hours, compared with what it was after ten minutes
//   node tools/night/memory.mjs --minutes 10    a short run, compared with what it was after two
// The server is one of its own on a folder of its own, and every value is made up.
import { execFileSync } from "node:child_process";
import { parseArgs } from "node:util";
import { chromium } from "@playwright/test";
import { startNow } from "../measure/now.mjs";
import { middle, opened, pause } from "../measure/page.mjs";

const { values: asked } = parseArgs({ options: { minutes: { type: "string", default: "120" } } });
const minutes = Number(asked.minutes);
/** When the first figure is taken, in minutes. */
const first = Math.min(10, Math.max(0.5, minutes / 5));
/**
 * How much more there may be at the end, in MB. In ten minutes on a PC the server went from 33 to 34, the whole browser stayed between 250
 * and 265, and the page's script went from 7.0 to 7.5: these are some times what one figure goes up and down by.
 */
const MARGINS = { server: 10, display: 40, "page's script": 4 };
const EVERY = 30_000;

/** The private memory of these processes together, in MB. */
function held(ids) {
  const ask = `(Get-Process -Id ${ids.join(",")} -ErrorAction SilentlyContinue | Measure-Object PrivateMemorySize64 -Sum).Sum`;
  const mb = Number(execFileSync("powershell", ["-NoProfile", "-Command", ask], { encoding: "utf8" })) / 1024 / 1024;
  if (!(mb > 0)) throw new Error(`there is no process ${ids.join(", ")} any more`);
  return mb;
}

execFileSync("npm run build --silent", { shell: true, stdio: "inherit" });
const browser = await chromium.launch();
let running;
try {
  running = await startNow(browser);
  const { page, devtools, metrics } = await opened(browser, running.addresses.heavy, { first: running.first });
  // A display loads itself anew between 4 and 6 at night, which would hide what had grown. Here it is 8 in the morning.
  const ahead = ((8 - new Date().getUTCHours() + 36) % 24) - 12;
  await devtools.send("Emulation.setTimezoneOverride", {
    timezoneId: `Etc/GMT${ahead > 0 ? "-" : "+"}${Math.abs(ahead)}`,
  });
  const whole = await browser.newBrowserCDPSession();
  const loaded = await page.evaluate(() => performance.timeOrigin);
  const sample = async () => {
    await devtools.send("HeapProfiler.collectGarbage");
    const { processInfo } = await whole.send("SystemInfo.getProcessInfo");
    return {
      server: held([running.pid()]),
      display: held(processInfo.map(({ id }) => id)),
      "page's script": (await metrics()).JSHeapUsedSize / 1024 / 1024,
    };
  };
  const names = Object.keys(MARGINS);
  const show = (at, one) =>
    console.log(`${at.padEnd(10)}${names.map((name) => one[name].toFixed(1).padStart(15)).join("")}`);
  console.log(`${"MB".padEnd(10)}${names.map((name) => name.padStart(15)).join("")}`);
  const all = [];
  const begun = Date.now();
  for (let at = EVERY; at <= minutes * 60_000; at += EVERY) {
    await pause(begun + at - Date.now());
    all.push({ at: at / 60_000, ...(await sample()) });
    show(`${(at / 60_000).toFixed(1)} min`, all.at(-1));
  }
  if ((await page.evaluate(() => performance.timeOrigin)) !== loaded)
    throw new Error("the display loaded its page again, so nothing can be said of what it holds");
  // What stands still holds what it held, and that would pass.
  const text = () => page.evaluate(() => document.querySelector(".host").shadowRoot.textContent);
  const was = await text();
  await pause(5000);
  if ((await text()) === was) throw new Error("what the display shows no longer changes");
  /** The middle of the last five figures up to this minute: one alone goes up and down. */
  const around = (until) => {
    const some = all.filter(({ at }) => at <= until).slice(-5);
    return Object.fromEntries(names.map((name) => [name, middle(some.map((one) => one[name]))]));
  };
  const [before, after] = [around(first), around(minutes)];
  console.log("");
  show(`at ${first} min`, before);
  show("at the end", after);
  for (const name of names) {
    const grew = after[name] - before[name];
    const is = `${name} grew by ${grew.toFixed(1)} MB, and may by ${MARGINS[name]}`;
    console.log(grew > MARGINS[name] ? `FAILED  ${is}` : `passed  ${is}`);
    if (grew > MARGINS[name]) process.exitCode = 1;
  }
} finally {
  await browser.close();
  await running?.stop();
}
