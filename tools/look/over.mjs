// The island and alerts on a made-up display: node tools/look.mjs over [state, theme folder, or several of them]
// A theme folder (it has a theme.json) is looked at instead of the themes below, in each of its palettes. A folder has a / or \ in it.
// "alerts" are all looks, sizes and places of an alert that the page itself shows.
// Each state in three sizes and three themes, over a bright picture and over cards. Says what of them is cut off, sticks out or is hard to
// read. "film" is one movement in single pictures, at the same moments each time.
import { cpSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { chromium } from "@playwright/test";
import { build } from "vite";
import { madeUpDisplay } from "../../tests/e2e/made-up-display.mjs";
import { ownServer } from "../../tests/e2e/server.mjs";

const OUT = "target/look-over";
const SIZES = [
  { width: 1920, height: 550 },
  { width: 1920, height: 1080 },
  { width: 720, height: 1280 },
];
const THEMES = ["sidegrid/classic", "mine/anime", "mine/cyberspec"].map((theme) => ({
  theme,
  called: theme.split("/")[1],
}));
const AT_ONCE = 4;
/** Of a movement, in ms. */
const MOMENTS = [0, 50, 100, 170, 250, 400, 700];

const LONG =
  "The processor is at 96 °C for five minutes now. The pump has stopped, or the fan at the back is full of dust again.";
const NAME = "A Very Long Song With Several Names in It (Live at the Old Harbour, Remastered)";
const said = (template) => ({ template, values: [] });
const alert = (words, more) => ({
  alert: { from: "alert", id: "hot", severity: "danger", text: said(words), since: 0, ...more },
});
const rule = (id, words) => ({ rule: { from: "rule", id, text: said(words), since: 0 } });
const open = {
  row: [
    { image: "media.cover", style: "cover", ratio: "1/1" },
    {
      col: [
        { text: "{media.title}", style: "title", lines: 2 },
        { text: "{media.artist}", style: "label" },
        { bar: "media.at" },
      ],
      grow: 1,
    },
    { button: "", icon: "pause", tap: { do: "media.toggle" } },
  ],
};
/** All that a theme can have in the colour of the accent, and so in that of the island. */
const parts = {
  bars: { col: [{ bar: "mem.load" }, { bar: "media.at", blocks: 8 }] },
  keys: {
    row: [
      { gauge: "mem.load" },
      { rings: ["mem.load", "media.at"] },
      { toggle: "media.playing", do: "media.toggle" },
      { button: "Play", icon: "pause", tap: { do: "media.toggle" } },
    ],
  },
};
const rules = [
  { id: "bars", title: "Bars", when: "media.playing", show: "Bars", icon: "cpu", open: parts.bars },
  { id: "keys", title: "Keys", when: "media.playing", show: "Keys", icon: "cpu", open: parts.keys },
  { id: "music", title: "Music", when: "media.playing", show: "{media.title}", icon: "music", open },
  {
    id: "timer",
    title: "Timer",
    when: "timer.running",
    show: "{timer.left}",
    icon: "timer",
    tap: { do: "media.toggle" },
  },
];
const values = [
  { value: "cpu.temp", label: "CPU" },
  { value: "gpu.temp", label: "GPU" },
  { value: "mem.load", icon: "memory" },
];
const full = { idle: ["time", "date", "values", "next"], values };
const all = {
  ...full,
  size: "L",
  scale: 1.5,
  opacity: 55,
  colors: { back: "#123a2c", text: "#d9ffe9" },
  line: "glow",
  font: "rajdhani",
  weight: 700,
  showSeconds: true,
  clock: "12",
  group: true,
};
const ask = {
  asks: [
    {
      id: "a",
      agent: "Claude Code",
      project: "example",
      tool: "Bash",
      fields: [{ name: "command", text: "npm test" }],
      left: 60_000,
    },
    { id: "b", agent: "Codex", tool: "shell", fields: [{ name: "command", text: "ls" }], left: 60_000 },
  ],
};
const SHORT = "12 GB are left on C.";
/** An alert that the page itself shows. `look` is what is other than usual of how it looks. */
const card = (look, more) => ({
  card: {
    ...{ id: "x", alert: "x", title: "The disk is nearly full", severity: "warning", text: said(SHORT) },
    ...{ since: Date.now() - 125_000, test: false },
    ...more,
    look: { style: "card", at: "t", behind: "nothing", size: "M", seconds: 0, ...look },
  },
});
const LEFT = { left: 60_000 };
const FOR = { seconds: 90 };
/** Every look, size and place, with a short and a long text. All over the page there is no place: there it is what else is on it. */
const ALERTS = Object.fromEntries(
  ["S", "M", "L"].flatMap((size) =>
    [SHORT, LONG].flatMap((words) => {
      const [text, end] = [said(words), `${size}-${words === LONG ? "long" : "short"}`];
      const long = {
        title: "The processor of this PC is much too hot",
        severity: "danger",
        waiting: 3,
        count: 4,
        test: true,
      };
      const more = { text, ...(words === LONG && long) };
      const stands = ["card", "banner"].flatMap((style) =>
        ["tl", "t", "r", "b"].map((at, i) => [
          `${style}-${at}-${end}`,
          { island: {}, ...card({ style, at, size, ...(i % 2 && FOR) }, { ...more, ...(i % 2 && LEFT) }) },
        ]),
      );
      const full = { style: "full", size };
      return [
        ...stands,
        [`full-${end}`, { island: {}, ...card(full, more) }],
        [`full-left-${end}`, { island: {}, ...card({ ...full, ...FOR }, { ...more, ...LEFT }) }],
        [`full-ask-${end}`, { island: {}, ...ask, ...card(full, more) }],
        [`full-info-${end}`, { island: {}, ...card(full, { ...more, severity: "info" }) }],
      ];
    }),
  ),
);
const WORDS = Array.from({ length: 12 }, () => LONG).join(" ");
const touch = (page) => page.locator(".island").click();
/** Another rule's text, with no more than another number in it, or in other letters. */
const again =
  (island, theme) =>
  async (page, display, { size, theme: own }) => {
    const asked = page.waitForResponse((answer) => answer.url().includes("/api/screen"));
    display.put({ screen: screen(size, theme ?? own, island) });
    await asked;
    await page.waitForTimeout(600);
  };
const LINE = "Backup of the desk, the pictures and everything else to the other house: 9 MB/s";
const reserve = (edge) => ({ island: { ...full, edge, reserve: true } });
/** What the island is, what it is told, and what is done with it. */
const STATES = {
  time: { island: {} },
  values: { island: full },
  black: { island: { ...full, colors: "black", line: "thin", shadow: false } },
  turn: { island: { ...full, every: 1 } },
  rule: { island: { rules }, ...rule("timer", "12:41") },
  "rule-long": { island: { rules }, ...rule("music", `${NAME} · ${NAME}`) },
  open: { island: { rules }, ...rule("music", NAME), act: touch },
  alert: { island: {}, ...alert("The processor is hot: 96 °C") },
  "alert-long": { island: { group: true }, ...alert(`${LONG} ${LONG}`, { waiting: 2, count: 3 }) },
  mark: { island: { close: 0.1 }, ...alert("The processor is hot", { waiting: 2 }), until: ".mark" },
  ask: { island: {}, ...ask },
  "ask-mark": { island: { close: 0.1 }, ...ask, ...alert("The processor is hot"), until: ".mark" },
  "ask-alert": { island: {}, ...ask, ...alert("The processor is hot: 96 °C") },
  bars: { island: { rules }, ...rule("bars", "Bars"), act: touch },
  keys: { island: { rules }, ...rule("keys", "Keys"), act: touch },
  "keys-black": { island: { rules, colors: "black" }, ...rule("keys", "Keys"), act: touch },
  "keys-chosen": {
    island: { rules, colors: { back: "accent", text: "#111111" } },
    ...rule("keys", "Keys"),
    act: touch,
  },
  heavier: { island: { rules }, ...rule("timer", LINE), act: again({ rules, weight: 900, font: "rajdhani" }) },
  larger: { island: { rules }, ...rule("timer", LINE), act: again({ rules, scale: 1.6 }) },
  themed: { island: { rules }, ...rule("timer", LINE), act: again({ rules }, "mine/cyberspec") },
  "open-themed": {
    island: { rules },
    ...rule("keys", "Keys"),
    act: async (page, ...of) => {
      await touch(page);
      await again({ rules }, "mine/anime")(page, ...of);
    },
  },
  "reserve-top": reserve("top"),
  "reserve-bottom": reserve("bottom"),
  "reserve-left": reserve("left"),
  "reserve-right": reserve("right"),
  notch: { island: { ...full, shape: "notch" } },
  bottom: { island: { rules, edge: "bottom", shape: "notch" }, ...rule("timer", "12:41") },
  left: { island: { ...full, edge: "left" } },
  right: { island: { rules, edge: "right", shape: "notch" }, ...rule("music", NAME) },
  "right-open": { island: { rules, edge: "right" }, ...rule("music", NAME), act: touch },
  "left-alert": { island: { edge: "left" }, ...alert(LONG) },
  all: { island: all },
  "all-rule": { island: { ...all, rules }, ...rule("music", NAME) },
  "all-open": { island: { ...all, rules }, ...rule("music", NAME), act: touch },
  "all-alert": { island: all, ...alert(LONG, { waiting: 2, count: 3 }) },
  "with-card": { island: {}, ...alert(LONG), ...card() },
  "with-card-bottom": { island: { edge: "bottom" }, ...alert(LONG), ...card({ at: "b" }) },
  "with-card-left": { island: { ...full, edge: "left" }, ...card({ at: "l" }, LEFT) },
  "with-card-ask": { island: {}, ...ask, ...card({ behind: "dim" }) },
  "card-longest": { island: full, ...card({}, { text: said(WORDS) }) },
  "banner-longest": { island: full, ...card({ style: "banner", at: "b" }, { text: said(WORDS) }) },
  "full-longest": { island: {}, ...card({ style: "full" }, { text: said(WORDS) }) },
  "full-beside-left": { island: { ...full, edge: "left" }, ...card({ style: "full" }, { text: said(LONG) }) },
  "full-beside-right": { island: { edge: "right" }, ...card({ style: "full" }, { text: said(LONG) }) },
  "card-dim": { island: full, ...card({ at: "c", behind: "dim" }) },
  "card-blur": { island: full, ...card({ at: "c", behind: "blur", ...FOR }, LEFT) },
  "card-info": { island: {}, ...card({ at: "br" }, { severity: "info", test: true }) },
  "card-key": { island: {}, ...card(FOR, LEFT), act: (page) => page.locator(".alert .seen").focus() },
  "ask-over-alert": {
    island: {},
    ...ask,
    ...card({ style: "full" }, { severity: "danger" }),
    // What is on an alert can't be touched the moment it comes.
    act: async (page) => {
      await page.waitForTimeout(550);
      await page.locator(".alert .asks").click();
    },
  },
  ...ALERTS,
};
const number = { format: 1, title: "Mine", icon: "cpu", view: { stat: "cpu.temp" } };
const on = (id, at) => ({ id, widget: "mine/value", at });
const screen = (size, theme, island) => ({
  format: 1,
  title: "Desk",
  size,
  grid: { columns: 4, rows: 2, gap: 8, pad: 8 },
  theme,
  island,
  background: { picture: "mine/bright.svg" },
  pages: [{ id: "one", title: "One", cards: [on("a", [0, 0, 1, 1]), on("b", [2, 0, 1, 1]), on("c", [1, 1, 1, 1])] }],
});
const PICTURE = `<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="800"><defs><linearGradient id="a" x2="1" y2="1"><stop stop-color="#fff6c9"/><stop offset=".5" stop-color="#8fd8ff"/><stop offset="1" stop-color="#ffb3d1"/></linearGradient></defs><rect width="1200" height="800" fill="url(#a)"/>${Array.from({ length: 40 }, (_, i) => `<circle cx="${(i * 157) % 1200}" cy="${(i * 211) % 800}" r="${20 + ((i * 13) % 50)}" fill="${i % 2 ? "#fff" : "#2b4a6b"}" opacity=".8"/>`).join("")}</svg>`;
const degrees = { unit: "°C", levels: { warning: 80, danger: 90 } };
const text = { type: "text" };
const known = {
  "cpu.temp": degrees,
  "gpu.temp": degrees,
  "mem.load": { unit: "%", max: 100 },
  "media.title": text,
  "media.artist": text,
  "media.cover": { type: "image" },
  "media.playing": { type: "bool" },
  "media.at": { unit: "%", max: 100 },
  "calendar.next": text,
  "calendar.next.at": { type: "time" },
};
const now = {
  "cpu.temp": 96,
  "gpu.temp": 61,
  "mem.load": 47,
  "media.title": NAME,
  "media.cover": "/api/picture/cover",
  "media.artist": "The Example Band",
  "media.playing": true,
  "media.at": 40,
  "calendar.next": "Dentist",
  "calendar.next.at": Date.now() + 25 * 60_000,
};

/** Runs in the page: what of the island and the alert is cut off or sticks out, and where its texts are. */
function looked() {
  const root = document.querySelector(".host").shadowRoot;
  const [found, texts] = [new Set(), []];
  for (const e of root.querySelectorAll(".over *")) {
    if (e.closest("svg") || !e.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
    const [box, style] = [e.getBoundingClientRect(), getComputedStyle(e)];
    // What only a keyboard brings up is one px large until then.
    if (box.width === 0 || box.height === 0 || e.closest(".seen")?.clientWidth <= 1) continue;
    const words = (e.textContent ?? "").trim();
    const name = `${e.className || e.localName} “${words.slice(0, 40)}”`;
    const isCut = e.scrollWidth > e.clientWidth + 1 || e.scrollHeight > e.clientHeight + 2;
    if (isCut && style.overflow !== "visible" && style.display !== "inline") found.add(`cut off: ${name}`);
    if (box.left < -1 || box.top < -1 || box.right > innerWidth + 1 || box.bottom > innerHeight + 1)
      found.add(`sticks out: ${name}`);
    const own = [...e.childNodes].filter((one) => one.nodeType === Node.TEXT_NODE && one.data.trim());
    for (const one of own) {
      const range = document.createRange();
      range.selectNodeContents(one);
      const { x, y, width, height } = range.getBoundingClientRect();
      texts.push({ name, color: style.color, x, y, width, height });
    }
  }
  return { found: [...found], texts };
}

/** Runs in the page: how well each text can be read on what is really behind it, where that is worst. */
async function read({ picture, texts }) {
  const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${picture}`)).blob());
  const brush = new OffscreenCanvas(bitmap.width, bitmap.height).getContext("2d", { willReadFrequently: true });
  brush.drawImage(bitmap, 0, 0);
  const one = new OffscreenCanvas(1, 1).getContext("2d");
  const light = (r, g, b) => {
    const [x, y, z] = [r, g, b].map((c) => (c / 255 <= 0.04045 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4));
    return 0.2126 * x + 0.7152 * y + 0.0722 * z;
  };
  return texts.flatMap(({ name, color, x, y, width, height }) => {
    one.clearRect(0, 0, 1, 1);
    one.fillStyle = color;
    one.fillRect(0, 0, 1, 1);
    const own = light(...one.getImageData(0, 0, 1, 1).data);
    const { data } = brush.getImageData(x, y, Math.max(width, 1), Math.max(height, 1));
    const under = [];
    for (let i = 0; i < data.length; i += 16) under.push(light(data[i], data[i + 1], data[i + 2]));
    under.sort((a, b) => a - b);
    const to = (share) => {
      const back = under[Math.floor((under.length - 1) * share)];
      return (Math.max(own, back) + 0.05) / (Math.min(own, back) + 0.05);
    };
    const worst = Math.min(to(0.05), to(0.95));
    return worst < 4.5 ? [`hard to read, ${worst.toFixed(1)}:1: ${name}`] : [];
  });
}

/** What is told comes one after the other, so that it is on the island when it is looked at. */
async function shown(display, page, { island, alert, rule, asks, card, act, until }, { size, theme }) {
  display.say("asks", { asks: [] });
  display.say("alert", { lit: [] });
  display.say("island", { hidden: false });
  // The screen is asked for, and what was there has gone. The same one needn't be asked for again.
  const next = JSON.stringify(island);
  if (next !== "{}" || display.has !== next) {
    const asked = page.waitForResponse((answer) => answer.url().includes("/api/screen"));
    display.put({ screen: screen(size, theme, island) });
    await asked;
    await page.waitForTimeout(350);
  } else
    for (const one of [".alert", '.island:not([data-mode="idle"])'])
      await page.locator(one).waitFor({ state: "detached" });
  display.has = next;
  if (asks) display.say("asks", { asks });
  if (alert ?? rule) display.say("island", { hidden: false, show: alert ?? rule });
  if (card) {
    display.say("alert", { lit: [], show: card });
    await page.locator(".alert:not([data-goes])").waitFor();
  }
  await page.locator(".island:not([data-goes])").waitFor();
  if (rule) await page.locator('.island[data-mode="rule"]').waitFor();
  if (asks || alert) await page.locator(".island[data-asks], .island .mark").first().waitFor();
  if (until) await page.locator(until).first().waitFor();
  await act?.(page, display, { size, theme });
}
/** What moves has come to rest. */
const still = (page) =>
  page.evaluate(async () => {
    await document.fonts.ready;
    const { shadowRoot } = document.querySelector(".host");
    const moving = () =>
      shadowRoot.getAnimations().filter((one) => one.effect?.getComputedTiming().endTime !== Infinity);
    for (let all = moving(); all.length > 0; all = moving()) await Promise.allSettled(all.map((one) => one.finished));
  });

/** A movement at the same moments each time, whatever this PC does meanwhile. */
async function film(display, page, name, where) {
  const { island, rule } = STATES.open;
  const stop = (at) =>
    page.evaluate((at) => {
      const all = document.querySelector(".host").shadowRoot.getAnimations();
      for (const one of all) {
        one.pause();
        one.currentTime = at;
      }
    }, at);
  const take = async (what, high = 180) => {
    for (const at of MOMENTS) {
      await stop(at);
      await page.screenshot({
        path: `${OUT}/film-${what}-${name}-${at}.png`,
        clip: { x: where.size.width / 2 - 500, y: 0, width: 1000, height: high },
      });
    }
    await page.evaluate(() => {
      for (const one of document.querySelector(".host").shadowRoot.getAnimations()) one.finish();
    });
  };
  const inFrame = () => page.evaluate(() => new Promise((done) => requestAnimationFrame(() => done())));
  await shown(display, page, { island, rule }, where);
  await still(page);
  await touch(page);
  await inFrame();
  await take("opens");
  await page.keyboard.press("Escape");
  await inFrame();
  await take("closes");
  await shown(display, page, { island: {} }, where);
  await still(page);
  const { card: show } = card({ behind: "dim" });
  display.say("alert", { lit: [], show });
  await page.locator(".alert").waitFor();
  await take("comes", 300);
  display.say("alert", { lit: [] });
  await page.locator(".alert[data-goes]").waitFor();
  await take("goes", 300);
}

/** A theme's folder, with its own colours and with each of its palettes: what a screen has as its theme, and what the pictures are called. */
function palettesOf(folder) {
  let doc;
  try {
    doc = JSON.parse(readFileSync(join(folder, "theme.json"), "utf8"));
  } catch (error) {
    throw new Error(`${folder} is not the folder of a theme: ${error.message}`);
  }
  const [name, use] = [basename(folder), `mine/${basename(folder)}`];
  const palettes = (doc.palettes ?? []).map(({ id }) => ({ theme: { use, palette: id }, called: `${name}-${id}` }));
  return [{ theme: use, called: name }, ...palettes];
}

export async function lookOver(given) {
  const isFolder = (one) => /[\\/]/.test(one);
  const folders = given.filter(isFolder).map((one) => resolve(one));
  const chosen = folders.length > 0 ? folders.flatMap(palettesOf) : THEMES;
  const asked = given.filter((one) => !isFolder(one));
  const names =
    asked.length > 0
      ? asked.flatMap((name) => (name === "alerts" ? Object.keys(ALERTS) : name))
      : [...Object.keys(STATES), "film"];
  const unknown = names.find((name) => name !== "film" && !STATES[name]);
  if (unknown) throw new Error(`There is no ${unknown}. There are: ${Object.keys(STATES).join(", ")}, film.`);
  await build({ logLevel: "warn" });
  rmSync(OUT, { recursive: true, force: true });
  mkdirSync(OUT, { recursive: true });
  const server = ownServer("clock");
  // Two of the states are about going to these.
  const own = ["anime", "cyberspec"].map(
    (name) => `crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.${name}/themes/${name}`,
  );
  for (const folder of [...own, ...folders]) {
    const to = join(server.folder, "mine/themes", basename(folder));
    rmSync(to, { recursive: true, force: true });
    cpSync(folder, to, { recursive: true });
  }
  const browser = await chromium.launch();
  const found = new Map();
  const jobs = SIZES.flatMap((size) => chosen.map((one) => ({ size, ...one })));
  let pictures = 0;
  try {
    const token = await server.start();
    const themes = async (path, answer, add) => {
      const given = await fetch(`${server.display()}${path.slice(1)}`, {
        headers: { authorization: `Bearer ${token}` },
      });
      if (!given.ok) add(`the server says ${given.status}: ${(await given.clone().text()).slice(0, 300)}`, "all");
      answer.writeHead(given.status, { "content-type": given.headers.get("content-type") ?? "" });
      answer.end(Buffer.from(await given.arrayBuffer()));
    };
    const serves = (add) => (request, answer) => {
      // The palette is in what is asked for.
      if (request.url.startsWith("/api/themes/")) {
        themes(request.url, answer, add);
        return true;
      }
      const send = (type, body) => answer.writeHead(200, { "content-type": type }).end(body);
      const file = (name) => request.url.startsWith(`/api/library/${name}`);
      if (file("bright.svg") || request.url.startsWith("/api/picture/")) return send("image/svg+xml", PICTURE);
      if (request.url.startsWith("/api/fonts/rajdhani/"))
        return send("font/ttf", readFileSync("tests/fixtures/fonts/rajdhani-700.ttf"));
      if (!request.url.startsWith("/api/fonts/")) return undefined;
      return send(
        "application/json",
        JSON.stringify({ faces: [{ file: "rajdhani.woff2", weight: "700", slant: false }] }),
      );
    };
    const one = async () => {
      for (let where = jobs.shift(); where; where = jobs.shift()) {
        const { size, theme, called } = where;
        const name = `${size.width}x${size.height}-${called}`;
        const add = (what, state) => found.set(`${state}: ${what}`, [...(found.get(`${state}: ${what}`) ?? []), name]);
        const display = await madeUpDisplay({
          screen: screen(size, theme, {}),
          widgets: { "mine/value": number },
          known,
          values: now,
          serves: serves(add),
          more: { commands: { "media.toggle": { title: "Play" } } },
        });
        const page = await browser.newPage({ viewport: size });
        page.setDefaultTimeout(10_000);
        page.on("pageerror", (error) => add(`an error: ${error.message}`, "all"));
        page.on("console", (one) => one.type() === "error" && add(`an error: ${one.text().slice(0, 200)}`, "all"));
        await page.goto(display.address);
        await page.locator(".island").waitFor();
        for (const state of names) {
          try {
            if (state === "film") {
              if (size.height === 550) await film(display, page, called, where);
              continue;
            }
            await shown(display, page, STATES[state], where);
            await still(page);
            await page.screenshot({ path: `${OUT}/${state}-${name}.png` });
            pictures += 1;
            const { found: wrong, texts } = await page.evaluate(looked);
            const hide = (is) =>
              page.evaluate((is) => {
                const { style } = document.querySelector(".host").shadowRoot.querySelector(".over");
                style.setProperty("-webkit-text-fill-color", is ? "transparent" : "");
              }, is);
            for (const what of wrong) add(what, state);
            // The colours are the same in all of these.
            if (ALERTS[state] && !state.includes("M-")) continue;
            await hide(true);
            const picture = (await page.screenshot()).toString("base64");
            await hide(false);
            for (const what of await page.evaluate(read, { picture, texts })) add(what, state);
          } catch (error) {
            add(`it isn't there: ${error.message.split("\n")[0]}`, state);
          }
        }
        await page.close();
        await display.remove();
      }
    };
    await Promise.all(Array.from({ length: AT_ONCE }, one));
    for (const [what, where] of [...found].sort()) console.log(`${what} (${where.join(", ")})`);
    console.log(`\n${pictures} pictures in ${OUT}`);
  } finally {
    await browser.close();
    await server.remove();
  }
}
