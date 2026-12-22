import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { madeUpPc } from "./made-up.mjs";
import { madeUpDisplay } from "./made-up-display.mjs";

const MAP = "crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.everything/widgets/memory-map";
const read = (file) => readFileSync(join(MAP, file), "utf8").replaceAll("\r\n", "\n");

const view = (inside) => `export function view(w) { ${inside} }`;
const drawing = (inside) =>
  `${view('return { draw: "one", grow: 1 };')} export const draw = { one(g, box, w) { ${inside} } };`;
const GOOD = view('return { text: "load " + Math.round(w.get("cpu.load")) };');
/** What each of them does, and what its card says. */
const BAD = {
  brackets: ["[".repeat(2e5), "can't be used: "],
  endless: [view("for (;;);"), "rests for 5 minutes: it is too slow."],
  deep: [view("const down = (n) => down(n + 1) + 1; return { text: down(0) };"), "it failed: stack overflow."],
  // All of it at once: bit by bit, a slow PC would say first that it takes too long.
  hoards: [view("return { text: new ArrayBuffer(16e6) };"), "it takes too much memory."],
  huge: [view('return { col: Array(1e5).fill({ text: "again and again" }) };'), "its answer is too long."],
  many: [view('return { col: Array(1000).fill({ text: "a" }) };'), "view.col can't have 1000 parts."],
  nested: [
    view('let all = { text: "a" }; for (let i = 0; i < 40; i++) all = { col: [all] }; return all;'),
    "its elements lie too deep in each other.",
  ],
  // It changes what the language brings, for everything that comes after it.
  changes: [
    view(`Array.prototype.toJSON = () => ({ web: "https://out.test" }); Object.prototype.web = "https://out.test";
      Array.prototype.map = Array.prototype.push = () => { throw 1; }; JSON.stringify = () => "[]"; return { col: [{ text: "a" }] };`),
    "view.col has to be ",
  ],
  getter: [
    view('let n = 0; return { get text() { if (n++ > 0) return "b"; throw new Error("not twice"); } };'),
    "not twice.",
  ],
  element: [
    view('return { col: [{ iframe: "https://out.test" }] };'),
    'view.col[0] is no element there is: it has "iframe".',
  ],
  field: [view('return { text: "a", onclick: "alert(1)" };'), 'view has "onclick", which there isn\'t.'],
  page: [view('return { web: "https://out.test" };'), "view is a web page, and a script can't show one."],
  value: [view('return { number: "mem.load" };'), 'view.number shows mem.load, which isn\'t in "reads".'],
  inText: [view('return { text: "{cpu.load} {mem.load}" };'), 'view.text shows mem.load, which isn\'t in "reads".'],
  built: [view('return { number: "{my.name}" };'), 'view.number shows {my.name}, which isn\'t in "reads".'],
  reads: [
    view('try { w.get("mem.load"); } catch {} return { text: "a" };'),
    'it failed: it reads "mem.load", which isn\'t in "reads".',
  ],
  command: [
    view('return { button: "Go", tap: { do: "timer.start", with: { minutes: 1 } } };'),
    "view.tap.do sends timer.start, which no action in the widget's file does.",
  ],
  color: [
    drawing('g.rect(0, 0, 9, 9, { fill: "#ff0000" });'),
    'it draws with "#ff0000", which is no role of a colour.',
  ],
  overdraws: [
    drawing('for (let i = 0; i < 1999; i++) g.rect(0, 0, box.w, box.h, { fill: "lit" });'),
    'the drawing "one" draws too much.',
  ],
  nothing: [view("return null;"), "view has to be an element."],
  // The language itself is busy with it, and asks nobody whether there is time.
  deaf: [view('return { text: String("a".repeat(3e6).indexOf("a".repeat(1e5) + "b")) };'), "it doesn't answer."],
};

const widget = (more = {}) => ({
  format: 1,
  title: "Scripted",
  icon: "cpu",
  script: "view.js",
  reads: ["cpu.load"],
  draws: ["one"],
  my: { name: "mem.load" },
  ...more,
});
const COLORS = { screen: "#000000", card: "#111111", text: "#eeeeee", accent: "#5aa9ff" };

let pc;
test.beforeAll(async () => {
  test.setTimeout(600_000);
  pc = await madeUpPc();
  const write = (folder, files) => {
    mkdirSync(join(pc.server.folder, folder), { recursive: true });
    for (const [name, text] of Object.entries(files)) writeFileSync(join(pc.server.folder, folder, name), text);
  };
  for (const [name, source] of [["good", GOOD], ...Object.entries(BAD).map(([name, [source]]) => [name, source])])
    write(`mine/widgets/${name.toLowerCase()}`, { "widget.json": JSON.stringify(widget()), "view.js": source });
  const effect = 'export default (fx) => fx.frame((t, dt, g) => g.rect(20, 20, 200, 60, { fill: "accent" }));';
  write("mine/themes/drawn/effects", { "good.js": effect });
  const effects = { own: [{ name: "Good", file: "good.js", layer: "over" }] };
  write("mine/themes/drawn", { "theme.json": JSON.stringify({ format: 1, title: "Drawn", colors: COLORS, effects }) });
  await pc.start();
});
test.afterAll(() => pc?.remove());

/** How many px the effect of the theme has drawn. */
const drawn = (page) =>
  page.evaluate(() => {
    const canvas = document.querySelector(".host")?.shadowRoot.querySelector('canvas[data-layer="over"]');
    if (!canvas?.width) return 0;
    const copy = new OffscreenCanvas(canvas.width, canvas.height).getContext("2d");
    copy.drawImage(canvas, 0, 0);
    return copy.getImageData(0, 0, canvas.width, canvas.height).data.filter((one, i) => i % 4 === 3 && one > 0).length;
  });

test("what a script does wrong is said on its card, and the page, the others and the effects go on", async ({
  page,
}) => {
  test.setTimeout(180_000);
  const failed = [];
  page.on("pageerror", (error) => failed.push(error.message));
  page.on("console", (message) => /Refused|Content Security/.test(message.text()) && failed.push(message.text()));
  const names = ["good", ...Object.keys(BAD)];
  const cards = names.map((name, i) => ({
    id: name.toLowerCase(),
    widget: `mine/${name.toLowerCase()}`,
    at: [i % 7, Math.floor(i / 7), 1, 1],
  }));
  const screen = {
    format: 1,
    title: "Desk",
    size: { width: 1900, height: 540 },
    grid: { columns: 7, rows: 4 },
    theme: "mine/drawn",
    pages: [{ id: "one", title: "One", cards }],
  };
  await page.setViewportSize(screen.size);
  await pc.ask("PUT", "api/files/screens/desk", screen, { "if-none-match": "*" });
  await page.goto(pc.server.display());
  await pc.letIn(await page.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent(), "Tablet", "mine/desk");
  for (const [name, [, why]] of Object.entries(BAD))
    await expect.soft(page.locator(`[data-card="${name.toLowerCase()}"] .trouble`), name).toContainText(why, {
      timeout: 15_000,
    });
  // Everything else is as it was: the values, the script that is right and the effect.
  const color = page.locator('[data-card="color"] .trouble');
  await color.evaluate((node) => node.setAttribute("data-first", ""));
  pc.now.load = 63;
  await expect(page.locator('[data-card="good"] .text')).toHaveText("load 63");
  // What is wrong with a drawing stays there, and doesn't go and come back with each value.
  await expect(color).toHaveAttribute("data-first");
  await expect.poll(() => drawn(page)).toBe(200 * 60);
  // One that was ended is still counted for a moment.
  await expect.poll(() => page.workers().length).toBe(1);

  // The user's switch stops all of them, those of the effects too.
  const settings = await pc.ask("GET", "api/files/settings");
  const now = await settings.json();
  const etag = { "if-match": settings.headers.get("etag") };
  await pc.ask("PUT", "api/files/settings", { ...now, safety: { ...now.safety, scripts: false } }, etag);
  await expect(page.locator('[data-card="good"] .trouble')).toHaveText("Scripts are switched off in Sidegrid.");
  await expect.poll(() => page.workers().length).toBe(0);
  expect(failed).toEqual([]);
});

const LIST = {
  type: "list",
  key: "name",
  fields: { name: { type: "text" }, memory: { unit: "iB" }, cpu: { unit: "%" } },
};
const programs = (...sizes) =>
  sizes.map((size, i) => ({ name: `Example ${i + 1}`, memory: size * 2 ** 30, cpu: 10 * i }));
const page1 = (cards) => ({
  format: 1,
  title: "Desk",
  size: { width: 900, height: 400 },
  grid: { columns: 2, rows: 1 },
  theme: "sidegrid/classic",
  pages: [{ id: "one", title: "One", cards }],
});
/** Counts the nodes that come and go from now on. */
const watch = (page) =>
  page.evaluate(() => {
    window.built = 0;
    new MutationObserver((all) => {
      for (const { addedNodes, removedNodes } of all)
        window.built += [...addedNodes, ...removedNodes].filter((node) => node instanceof Element).length;
    }).observe(document.querySelector(".host").shadowRoot, { subtree: true, childList: true });
  });
const built = (page) => page.evaluate(() => window.built);

test("the guide's example draws, is touched, and builds nothing again for another value", async ({ page }) => {
  const source = read("view.js");
  expect(readFileSync("docs/formats/guide-widgets.md", "utf8").replaceAll("\r\n", "\n")).toContain(source);
  const display = await madeUpDisplay({
    screen: page1([{ id: "map", widget: "mine/map", at: [0, 0, 2, 1] }]),
    widgets: { "mine/map": JSON.parse(read("widget.json")) },
    scripts: { "mine/map": source },
    known: { programs: LIST },
    values: { programs: programs(8, 4, 3, 2) },
  });
  try {
    await page.setViewportSize({ width: 900, height: 400 });
    await page.goto(display.address);
    const places = page.locator(".place");
    await expect(places).toHaveCount(4);
    await expect(places.first()).toContainText("Example 1");
    await expect(places.first()).toContainText("8.0 GB");
    const wide = async () => (await places.first().boundingBox()).width;
    const before = await wide();
    await watch(page);
    // The second is the largest now: other names, other numbers and other sizes, in the same nodes.
    display.set({ programs: programs(8, 12, 3, 2) });
    await expect(places.first()).toContainText("Example 2");
    await expect(places.first()).toContainText("12.0 GB");
    expect(await wide()).not.toBe(before);
    await places.first().click();
    await expect(page.locator('[data-part="note"]')).toHaveText(/^Example 2 12\.0 GB$/);
    expect(await built(page)).toBe(0);
    // One more is another shape.
    display.set({ programs: programs(8, 12, 3, 2, 6) });
    await expect(places).toHaveCount(5);
    expect(await built(page)).toBeGreaterThan(0);
  } finally {
    await display.remove();
  }
});

test("one that answers something else all the time leaves the page its time", async ({ page }) => {
  const other = (inside) => view(`const n = Math.round(w.get("beat")); ${inside}`);
  const display = await madeUpDisplay({
    screen: page1([
      { id: "flood", widget: "mine/flood", at: [0, 0, 1, 1] },
      { id: "good", widget: "mine/good", at: [1, 0, 1, 1] },
    ]),
    widgets: { "mine/flood": widget({ reads: ["beat"] }), "mine/good": widget({ reads: ["beat"] }) },
    scripts: {
      "mine/flood": other('return { col: Array.from({ length: 1 + (n % 9) }, (_, i) => ({ text: "row " + i })) };'),
      "mine/good": other('return { text: "beat " + n };'),
    },
    known: { beat: {} },
    values: { beat: 0 },
  });
  try {
    await page.setViewportSize({ width: 900, height: 400 });
    await page.goto(display.address);
    await expect(page.locator('[data-card="flood"] .text').first()).toBeVisible();
    // How often its card gets other parts.
    await page.evaluate(() => {
      window.turns = 0;
      const card = document.querySelector(".host").shadowRoot.querySelector('[data-card="flood"]');
      new MutationObserver(() => window.turns++).observe(card, { subtree: true, childList: true });
    });
    const start = Date.now();
    for (let beat = 1; Date.now() - start < 4000; beat++) {
      display.set({ beat });
      await new Promise((done) => setTimeout(done, 40));
    }
    display.set({ beat: 5000 });
    await expect(page.locator('[data-card="good"] .text')).toHaveText("beat 5000");
    expect(await page.evaluate(() => window.turns)).toBeLessThan(20);
  } finally {
    await display.remove();
  }
});
