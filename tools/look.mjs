// Pictures of the studio, to be looked at: node tools/look.mjs [section, or section-state, or several of them]
// Every section in its states, in dark and light, in a small, a usual and a large window, and one at 150 %. They go to target/look/. Lists
// what is cut off, what sticks out and text that is hard to read. It fails nothing: whether it is good is for who looks at it.
// The server is one of its own, on a folder of its own, and every name and value is made up.
import { mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "@playwright/test";
import { build } from "vite";
import { giveToken, ownServer } from "../tests/e2e/server.mjs";
import { icons } from "./icons.mjs";
import { findings } from "./look/findings.mjs";
import { sensors } from "./look/made-up.mjs";

const OUT = "target/look";
const WINDOWS = [
  { width: 960, height: 600 },
  { width: 1600, height: 940 },
  { width: 2560, height: 1300 },
];
/** A usual screen at 150 %. */
const LARGE = { viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1.5 };
const AT_ONCE = 4;

/**
 * What the studio is looked at in: a file per section in look/states/, which has its name.
 *   name      what the picture is called
 *   at        where it is, when that is not just the section
 *   page      a script that is looked at instead of the studio, for a part that no section has yet. `at` is what its address says
 *   files     what the user has made, by its name in the server's files. Those of all states are there for each of them
 *   before    what else lies in the server's folder, put there by a function that is given it
 *   answers   what the server is made to say, by its path. "gone": it doesn't answer. `{ events }`: a stream. A function: what it says
 *             itself, changed. Left out, it says it itself
 *   until     what is there when it can be looked at
 *   act       what is pressed first
 *   open      what is pressed in each window, for a menu: it closes when the window gets another size
 */
const STATES = "tools/look/states";
const states = [];
for (const file of readdirSync(STATES)) {
  const own = await import(pathToFileURL(resolve(STATES, file)));
  states.push(...own.states.map((state) => ({ section: file.replace(".mjs", ""), ...state })));
}
const only = process.argv.slice(2);
const jobs = states.filter(
  ({ section, name }) => only.length === 0 || only.includes(section) || only.includes(`${section}-${name}`),
);
/** What one state of a section has made is there for the others of it. */
const all = states.filter(({ section }) => jobs.some((job) => job.section === section));
if (jobs.length === 0) {
  console.error(
    `There is no ${only.join(" or ")}. There are: ${[...new Set(states.map((s) => s.section))].join(", ")}.`,
  );
  process.exit(1);
}

await build({ logLevel: "warn" });
rmSync(OUT, { recursive: true, force: true });
mkdirSync(OUT, { recursive: true });
// The studio shows where its files are, and the usual folder for that has the name of who runs this in it.
const scratch = resolve("target/look-data");
rmSync(scratch, { recursive: true, force: true });
process.env.TEMP = scratch;
process.env.TMP = scratch;
// Nothing here reaches the agents on this PC.
const home = join(scratch, "home");
mkdirSync(join(home, ".claude"), { recursive: true });
writeFileSync(join(home, ".claude/settings.json"), "{}\n");
writeFileSync(join(home, "sidegrid-hook.exe"), "");
const api = createServer((_, answer) => {
  answer.setHeader("content-type", "application/json");
  answer.end(JSON.stringify({ sensors }));
});
await new Promise((done) => api.listen(0, "127.0.0.1", done));
const more = { SIDEGRID_HOME: home, SIDEGRID_HOOK_PROGRAM: join(home, "sidegrid-hook.exe") };
const server = ownServer("clock,sensor-api,agents", more);
const network = { data: { address: `http://127.0.0.1:${api.address().port}` } };
writeFileSync(join(server.folder, "state/settings.json"), JSON.stringify({ format: 1, network }));
for (const { before } of all) before?.(server.folder);
const browser = await chromium.launch();
let pictures = 0;

const scripts = new Map();
/** A page of its own at the studio's address, so it may ask the server what the studio may. */
async function alone(page, { page: input, at = "" }) {
  if (!scripts.has(input)) {
    const options = { write: false, rolldownOptions: { input: resolve(input) } };
    scripts.set(input, build({ configFile: false, logLevel: "warn", plugins: [icons()], build: options }));
  }
  const { output } = await scripts.get(input);
  const script = output.find((file) => file.type === "chunk").code;
  const style = output.find((file) => file.fileName.endsWith(".css"))?.source ?? "";
  const send = (path, contentType, body) =>
    page.route(`**/studio/${path}`, (route) => route.fulfill({ contentType, body }));
  await send("alone.js", "text/javascript", script);
  await send("alone.css", "text/css", String(style));
  const head = '<!doctype html><link rel="stylesheet" href="alone.css">';
  await send("alone.html", "text/html", `${head}<div id="app"></div><script type="module" src="alone.js"></script>`);
  await page.goto(server.studio(at).replace("/studio/", "/studio/alone.html"));
}

/** The studio in one state, ready to be looked at. */
async function open(state, options) {
  const page = await browser.newPage(options);
  page.setDefaultTimeout(15_000);
  const wrong = [];
  page.on("pageerror", (error) => wrong.push(`an error: ${error.message}`));
  for (const [path, answer] of Object.entries(state.answers ?? {}))
    await page.route(
      (url) => url.pathname === path,
      async (route) => {
        if (answer === "gone") return route.abort();
        if (typeof answer === "function") {
          const own = await fetch(server.display() + path.slice(1), { headers: { authorization: `Bearer ${token}` } });
          return route.fulfill({ json: answer(await own.json()) });
        }
        const isStream = answer.events !== undefined;
        return route.fulfill(isStream ? { contentType: "text/event-stream", body: answer.events } : { json: answer });
      },
    );
  if (state.page) await alone(page, state);
  else await page.goto(server.studio(state.at ?? state.section));
  await giveToken(page, token);
  await state.until(page).first().waitFor();
  await state.act?.(page);
  return { page, wrong };
}

async function take(page, name) {
  // What moves has come to rest, and the fonts are there.
  await page.evaluate(async () => {
    await document.fonts.ready;
    const ends = document.getAnimations().filter((a) => a.effect?.getComputedTiming().endTime !== Infinity);
    await Promise.allSettled(ends.map((a) => a.finished));
  });
  await page.screenshot({ path: `${OUT}/${name}.png` });
  pictures += 1;
  return page.evaluate(findings);
}

async function look(state) {
  const name = `${state.section}-${state.name}`;
  /** What was found, with the pictures it is in. */
  const found = new Map();
  const add = (list, where) => {
    for (const what of list) found.set(what, [...(found.get(what) ?? []), where]);
  };
  try {
    const usual = await open(state, { viewport: WINDOWS[1] });
    for (const window of WINDOWS) {
      await usual.page.setViewportSize(window);
      await state.open?.(usual.page);
      for (const light of [false, true]) {
        await usual.page.evaluate((is) => {
          document.documentElement.dataset.look = is ? "light" : "dark";
        }, light);
        const where = `${window.width}${light ? "-light" : ""}`;
        add(await take(usual.page, `${name}-${where}`), where);
      }
    }
    await usual.page.close();
    const large = await open(state, LARGE);
    await state.open?.(large.page);
    add(await take(large.page, `${name}-150`), "150");
    await large.page.close();
    add([...usual.wrong, ...large.wrong], "all");
  } catch (error) {
    add([`it isn't there: ${error.message.split("\n")[0]}`], "all");
  }
  console.log(`${found.size > 0 ? "look" : "ok  "}  ${name}`);
  for (const [what, where] of found) console.log(`        ${what} (${where.join(", ")})`);
}

/** Saves a file as the studio does. */
async function put([name, file]) {
  const headers = { authorization: `Bearer ${token}`, "content-type": "application/json", "if-none-match": "*" };
  const answer = await fetch(`${server.display()}api/files/${name}`, {
    method: "PUT",
    headers,
    body: JSON.stringify(file),
  });
  if (!answer.ok) throw new Error(`${name}: ${answer.status} ${await answer.text()}`);
}

let token;
try {
  token = await server.start();
  await Promise.all(all.flatMap((state) => Object.entries(state.files ?? {})).map(put));
  const waiting = [...jobs];
  const one = async () => {
    for (let state = waiting.shift(); state; state = waiting.shift()) await look(state);
  };
  await Promise.all(Array.from({ length: AT_ONCE }, one));
  console.log(`\n${pictures} pictures in ${OUT}`);
} finally {
  await browser.close();
  await server.remove();
  api.close();
  rmSync(scratch, { recursive: true, force: true, maxRetries: 5 });
}
