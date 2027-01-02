// Pictures of the studio, to be looked at: node tools/look.mjs [section, or section-state, or several of them]
// Every section in its states, in dark and light, in a small, a usual and a large window, and one at 150 %. They go to target/look/. Lists
// what is cut off, what sticks out and text that is hard to read. It fails nothing: whether it is good is for who looks at it.
// The server is one of its own, on a folder of its own, and every name and value is made up.
// `node tools/look.mjs over` is for what lies over a page of a display instead, `over <folder of a theme>` for that in a theme: see look/over.mjs.
// `node tools/look.mjs keys [section]` goes through the states without a mouse: see look/keys.mjs.
// `node tools/look.mjs targets` is what a display shows while its touch is set up: see look/targets.mjs.
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "@playwright/test";
import { build } from "vite";
import { giveToken, ownServer } from "../tests/e2e/server.mjs";
import { colours, findings } from "./look/findings.mjs";
import * as keys from "./look/keys.mjs";
import { monitors, sensors } from "./look/made-up.mjs";
import { lookOver } from "./look/over.mjs";
import { lookTargets } from "./look/targets.mjs";

const OUT = "target/look";
const WINDOWS = [
  { width: 960, height: 600 },
  { width: 1600, height: 940 },
  { width: 2560, height: 1300 },
];
/** A usual screen at 150 %. */
const LARGE = { viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1.5 };
/** The windows beside the studio: the least there is, the usual one, and a large one. Then the least at 150 % (desktop/src/windows.rs). */
const BESIDE = [
  { width: 760, height: 520 },
  { width: 1000, height: 720 },
  { width: 1600, height: 940 },
];
const BESIDE_LARGE = { viewport: { width: 507, height: 347 }, deviceScaleFactor: 1.5 };
const AT_ONCE = 4;

/**
 * What the studio is looked at in: a file per section in look/states/, which has its name.
 *   name      what the picture is called
 *   at        where it is, when that is not just the section
 *   window    which of the app's other windows it is, such as "settings"
 *   elsewhere the studio on another PC: `in` is one that was let in, and `new` one that wasn't yet
 *   isInApp   whether it is looked at as in the app, for what a browser doesn't show
 *   app       for the page that is in the app itself: what the app says to it, by its command. `{ no }`: it isn't done, and why
 *   says      what the app says to a page of the studio, by its command
 *   files     what the user has made, by its name in the server's files. Those of all states are there for each of them
 *   before    what else lies in the server's folder, put there by a function that is given it
 *   answers   what the server is made to say, by its path. "gone": it doesn't answer. "waits": nobody hears anything yet. `{ events }`: a stream. `{ refuses }`: no, and why. A function: what it says
 *             itself, changed. Left out, it says it itself
 *   until     what is there when it can be looked at
 *   act       what is pressed first
 *   open      what is pressed in each window, for a menu: the one of the window before is closed first
 */
const STATES = "tools/look/states";
const states = [];
for (const file of readdirSync(STATES)) {
  const own = await import(pathToFileURL(resolve(STATES, file)));
  states.push(...own.states.map((state) => ({ section: file.replace(".mjs", ""), ...state })));
}
const only = process.argv.slice(2);
if (only[0] === "over") {
  await lookOver(only.slice(1));
  process.exit(0);
}
if (only[0] === "targets") {
  await lookTargets();
  process.exit(0);
}
const isKeys = only[0] === "keys";
if (isKeys) only.shift();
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
await build({ logLevel: "warn", configFile: "vite.rescue.config.ts" });
if (isKeys) keys.begin();
else {
  rmSync(OUT, { recursive: true, force: true });
  mkdirSync(OUT, { recursive: true });
}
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
const network = { data: { address: `http://127.0.0.1:${api.address().port}` }, edit: true };
writeFileSync(join(server.folder, "state/settings.json"), JSON.stringify({ format: 1, network }));
for (const { before } of all) before?.(server.folder);
// Each of them does one thing after the other for all of its pages.
const browsers = await Promise.all(Array.from({ length: isKeys ? 2 : 1 }, () => chromium.launch()));
let opened = 0;
let pictures = 0;

/** The studio in one state, ready to be looked at. */
async function open(state, options) {
  const page = await browsers[opened++ % browsers.length].newPage(options);
  page.setDefaultTimeout(15_000);
  const wrong = [];
  page.on("pageerror", (error) => wrong.push(`an error: ${error.message}`));
  await page.addInitScript(colours);
  for (const [path, answer] of Object.entries({ "/api/monitors": { monitors }, ...state.answers }))
    await page.route(
      (url) => url.pathname === path,
      async (route) => {
        if (answer === "gone") return route.abort();
        if (answer === "waits") return;
        if (typeof answer === "function") {
          const own = await fetch(server.display() + path.slice(1), { headers: { authorization: `Bearer ${token}` } });
          return route.fulfill({ json: answer(await own.json()) });
        }
        if (answer.refuses) {
          const { status = 422, ...error } = answer.refuses;
          return route.fulfill({ status, json: { error } });
        }
        const isStream = answer.events !== undefined;
        return route.fulfill(isStream ? { contentType: "text/event-stream", body: answer.events } : { json: answer });
      },
    );
  if (state.app) {
    await page.route("http://rescue.localhost/**", (route) => {
      const name = new URL(route.request().url()).pathname.slice(1) || "index.html";
      const types = { html: "text/html", js: "text/javascript", css: "text/css", woff2: "font/woff2" };
      const contentType = types[name.split(".").pop()];
      const file = join("desktop/gen/rescue", name);
      return existsSync(file) ? route.fulfill({ contentType, body: readFileSync(file) }) : route.abort();
    });
    await page.addInitScript((says) => {
      const invoke = async (command) => {
        if (says[command]?.no) throw says[command].no;
        return says[command];
      };
      window.__TAURI_INTERNALS__ = { invoke };
    }, state.app);
    await page.goto("http://rescue.localhost/");
  } else if (state.window || state.isInApp)
    // As in the app, which the windows beside the studio are always in.
    await page.addInitScript((says) => {
      window.__TAURI_INTERNALS__ = { invoke: async (command) => says[command] };
    }, state.says ?? {});
  if (state.elsewhere) {
    const studio = `${server.display()}studio/`;
    await page.goto(studio);
    if (state.elsewhere === "in") {
      await page.evaluate((key) => localStorage.setItem("sidegrid-editor", key), editor);
      await page.goto(`${studio}?#${state.at ?? "screens"}`);
    }
  } else if (state.window && !state.app) {
    await page.goto(server.studio(state.at).replace("/studio/", `/studio/?window=${state.window}`));
  } else if (!state.app) await page.goto(server.studio(state.at ?? state.section));
  if (!state.elsewhere) await giveToken(page, token);
  await state.until(page).first().waitFor();

  await state.act?.(page);
  return { page, wrong };
}

async function take(page, name) {
  // What moves has come to rest, and the fonts are there.
  await page.evaluate(async () => {
    await document.fonts.ready;
    // What is in a card is asked by itself: the page says nothing of it.
    const roots = [document, ...[...document.querySelectorAll(".host")].flatMap(({ shadowRoot }) => shadowRoot ?? [])];
    const all = roots.flatMap((root) => root.getAnimations());
    const ends = all.filter((a) => a.effect?.getComputedTiming().endTime !== Infinity);
    // One that is paused never ends.
    await Promise.race([
      Promise.allSettled(ends.map((a) => a.finished)),
      new Promise((done) => setTimeout(done, 5000)),
    ]);
  });
  await page.screenshot({ path: `${OUT}/${name}.png` });
  pictures += 1;
  return page.evaluate(findings);
}

async function look(state) {
  const name = `${state.section}-${state.name}`;
  const windows = state.window ? BESIDE : WINDOWS;
  /** What was found, with the pictures it is in. */
  const found = new Map();
  const add = (list, where) => {
    for (const what of list) found.set(what, [...(found.get(what) ?? []), where]);
  };
  try {
    const usual = await open(state, { viewport: windows[1] });
    for (const window of windows) {
      await usual.page.setViewportSize(window);
      if (state.open)
        await usual.page.evaluate(() => {
          for (const one of document.querySelectorAll(":popover-open")) one.hidePopover();
        });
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
    const large = await open(state, state.window ? BESIDE_LARGE : LARGE);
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

/** Lets another PC in to edit, and gives its key. */
async function letIn() {
  const pair = `${server.display()}api/pair`;
  const { code, secret } = await (await fetch(pair, { method: "POST" })).json();
  const headers = { authorization: `Bearer ${token}`, "content-type": "application/json" };
  const body = JSON.stringify({ code, title: "Laptop" });
  await fetch(`${server.display()}api/editors/pair`, { method: "POST", headers, body });
  return (await (await fetch(pair, { headers: { authorization: `Bearer ${secret}` } })).json()).key;
}

let token;
let editor;
try {
  token = await server.start();
  editor = await letIn();
  const files = all.flatMap((state) => Object.entries(state.files ?? {}));
  const isPiece = ([name]) => name.startsWith("pieces/");
  const isScreen = ([name]) => name.startsWith("screens/");
  // What a screen has on it is there before it.
  const isChanges = ([name]) => name.startsWith("changes/");
  // A widget names what it shares, a screen its widgets.
  await Promise.all(files.filter(isPiece).map(put));
  await Promise.all(files.filter((one) => !isPiece(one) && !isScreen(one) && !isChanges(one)).map(put));
  await Promise.all(files.filter(isChanges).map(put));
  await Promise.all(files.filter(isScreen).map(put));
  const waiting = [...jobs];
  const one = async () => {
    for (let state = waiting.shift(); state; state = waiting.shift())
      await (isKeys ? keys.walk(state, open) : look(state));
  };
  await Promise.all(Array.from({ length: isKeys ? 2 * AT_ONCE : AT_ONCE }, one));
  if (isKeys) await keys.end(browsers[0]);
  else console.log(`\n${pictures} pictures in ${OUT}`);
} finally {
  await Promise.all(browsers.map((browser) => browser.close()));
  await server.remove();
  api.close();
  rmSync(scratch, { recursive: true, force: true, maxRetries: 5 });
}
