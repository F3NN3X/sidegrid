import { cpSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { madeUpPc } from "./made-up.mjs";

const FIXTURES = "crates/sidegrid-formats/tests/fixtures/packages";
/** One of the user's own, with files that aren't what their names say. */
const odd = {
  format: 1,
  title: "Odd",
  colors: { screen: "#000000", card: "#111111", text: "#eeeeee", accent: "#5aa9ff" },
  fonts: [{ name: "body", file: "fake.woff2" }],
};
/** What no checker lets through, as if the server had a fault: nothing of it may reach a sheet as it is. */
const worse = {
  colors: { screen: "#000000", card: "#111111", text: "#eeeeee", accent: "url(http://out.test/a)", lit: "nothing" },
  background: { fill: { gradient: ["card", "text"], radial: "circle at 1px 1px), url(http://out.test/b" } },
  styles: {
    card: { box: { pad: 1e308, corners: "round 99999999", fill: "url(http://out.test/c)", line: "text/999" } },
    title: { text: { spacing: 1e9, weight: -5, font: "body" } },
    "card:hologram": { box: { fill: "text" } },
    nothing: { text: { fill: "text" } },
  },
};
const svg = (inside) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">${inside}</svg>`;

/** Drawings as no checker lets them through either: each alone would run something, ask somebody, or fill the page. */
const wicked = {
  gauge: svg('<script>window.ran = 1</script><path data-stroke="value" stroke="level" d="M0 0h9"/>'),
  bar: svg('<g data-repeat="x" onclick="window.ran = 1"><path fill="level" d="M0 0h9v9"/></g>'),
  card: svg('<foreignObject width="9" height="9"><p xmlns="http://www.w3.org/1999/xhtml">In</p></foreignObject>'),
  asks: svg('<image href="http://out.test/d.png" width="9" height="9"/>'),
  uses: svg('<use href="http://out.test/e#f"/>'),
  fills: svg('<path fill="url(http://out.test/g#h)" d="M0 0h9v9"/>'),
  styled: svg('<path style="fill:url(http://out.test/i)" d="M0 0h9v9"/>'),
  sheet: svg("<style>@import 'http://out.test/j'</style>"),
  huge: svg('<rect width="1e300" height="9" fill="text"/>'),
  many: svg('<path d="M0 0h9"/>'.repeat(6000)),
  animated: svg('<animate attributeName="href" to="javascript:window.ran=1"/>'),
  no: "<svg",
};
/** Two that are fine, and call something by the same name. */
const same = (color) =>
  svg(`<clipPath id="a"><path d="M0 0h9v9"/></clipPath><path clip-path="url(#a)" fill="${color}" d="M0 0h9v9"/>`);
const drawings = { ...wicked, "same-1": same("text"), "same-2": same("accent") };
worse.background.drawing = Object.keys(drawings);
worse.styles.tile = { box: { fill: { image: "bad.png" } } };

const card = (id, widget, at) => ({ id, widget: `sidegrid/${widget}`, at });
const cards = [
  card("glance", "glance", [0, 0, 12, 2]),
  card("cpu", "cpu", [0, 2, 6, 4]),
  card("history", "history", [6, 2, 6, 4]),
];
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 1280, height: 480 },
  grid: { columns: 12, rows: 6, gap: 8, pad: 8 },
  theme: "mine/cyberspec",
  pinned: [{ id: "rail", edge: "left", size: 64, rail: [{ pages: true }] }],
  pages: [
    { id: "one", title: "One", cards },
    { id: "two", title: "Two", theme: "mine/anime", cards: cards.map((one) => ({ ...one, id: `${one.id}-2` })) },
    { id: "odd", title: "Odd", theme: "mine/odd", cards: cards.map((one) => ({ ...one, id: `${one.id}-3` })) },
  ],
};

let pc;
let saved;
const said = [];
const outside = [];

test.beforeAll(async () => {
  test.setTimeout(600_000);
  pc = await madeUpPc();
  const themes = join(pc.server.folder, "mine/themes");
  for (const name of ["anime", "cyberspec"])
    cpSync(join(FIXTURES, `f3nn3x.${name}/themes/${name}`), join(themes, name), { recursive: true });
  const own = join(themes, "odd");
  mkdirSync(join(own, "fonts"), { recursive: true });
  mkdirSync(join(own, "drawings"));
  writeFileSync(join(own, "theme.json"), JSON.stringify(odd));
  writeFileSync(join(own, "fonts/fake.woff2"), "wOF2<script>alert(1)</script>");
  writeFileSync(join(own, "drawings/run.svg"), svg('<script>alert(1)</script><path d="M0 0h9" onclick="alert(2)"/>'));
  writeFileSync(
    join(own, "drawings/out.svg"),
    svg('<image href="http://out.test/d.png"/><use href="http://out.test/e#f"/>'),
  );
  await pc.start();
});
test.afterAll(() => pc?.remove());

async function put(changed) {
  const etag = saved ? { "if-match": saved } : { "if-none-match": "*" };
  const answer = await pc.ask("PUT", "api/files/screens/desk", changed, etag);
  saved = answer.headers.get("etag");
}

/** How the stage looks now: the font of its titles, and the fill of a card. */
const looks = (page, id = "cpu") =>
  page.locator(`[data-card="${id}"]`).evaluate((node) => {
    const title = node.querySelector('[data-part="title"]');
    return `${getComputedStyle(title).fontFamily} ${getComputedStyle(node).backgroundImage}`;
  });
const fits = async (page) => Number(await page.locator(".host").getAttribute("data-fits"));
/** Every card of the page has its sizes, also for the values that come after it, so only what happens next is counted. */
async function settled(page) {
  for (const { id } of cards) await expect(page.locator(`[data-card="${id}"] .body[data-fitted]`)).not.toHaveCount(0);
  // A slow page is there before its values, and those of the temperature come last.
  await expect(page.locator('[data-card="cpu"] .value:not(.room) [data-part="number"]').nth(1)).toHaveText("61");
  await expect(page.locator("[data-card] .body:not([data-fitted])")).toHaveCount(0);
}
/** Everything in a card, each with a mark; and how many of them there still are. */
const mark = (node) => {
  const all = [...node.querySelectorAll("*")];
  for (const one of all) one.marked = true;
  return all.length;
};
const marked = (node) => [...node.querySelectorAll("*")].filter((one) => one.marked).length;

test("a display wears its pages' themes, changes them without building a card again, and keeps nothing of them", async ({
  page,
}) => {
  test.setTimeout(300_000);
  page.on("console", (message) => said.push(`${message.type()}: ${message.text()}`));
  page.on("pageerror", (error) => said.push(`error: ${error.message}`));
  page.on("request", (request) => {
    if (!request.url().startsWith(pc.server.display())) outside.push(request.url());
  });
  const asked = [];
  page.on("request", (request) => request.url().includes("/api/themes/") && asked.push(request.url()));
  await page.route("**/api/themes/mine/odd?*", async (route) => {
    const answer = await route.fetch();
    const whole = await answer.json();
    const theme = { ...whole.theme, ...worse };
    await route.fulfill({ response: answer, json: { ...whole, theme, drawings, images: ["bad.png"] } });
  });
  await page.route("**/images/bad.png?*", (route) =>
    route.fulfill({ contentType: "image/png", body: "<script>window.ran = 1</script>" }),
  );
  await page.setViewportSize(screen.size);
  await put(screen);
  await page.goto(pc.server.display());
  const code = await page.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  await pc.letIn(code, "Tablet", "mine/desk");
  const cpu = page.locator('[data-card="cpu"]');
  await expect(cpu.locator(".body[data-fitted]")).toHaveCount(1);
  // The theme can come after the sizes.
  await expect.poll(() => looks(page)).toMatch(/sidegrid-\d/);
  const cyberspec = await looks(page);

  // The other page's theme was made ready while nothing else happened.
  await expect.poll(() => asked.some((url) => url.includes("/api/themes/mine/anime?"))).toBe(true);

  await settled(page);
  // Another theme, while the values go on: the same nodes, and one search for sizes.
  const [all, ran] = [await cpu.evaluate(mark), await fits(page)];
  pc.now.load = 61;
  await put({ ...screen, theme: "mine/anime" });
  await expect.poll(() => looks(page)).not.toBe(cyberspec);
  pc.now.load = 62;
  await expect(cpu.locator('.value:not(.room) [data-part="number"]').first()).toHaveText("62");
  expect(await cpu.evaluate(marked)).toBe(all);
  expect(await fits(page)).toBe(ran + 1);
  // Another palette of it changes no size.
  const anime = await looks(page);
  await put({ ...screen, theme: { use: "mine/anime", palette: "mecha" } });
  await expect
    .poll(() => cpu.evaluate((node) => getComputedStyle(node).backgroundColor))
    .toContain("0.0901961 0.109804 0.227451");
  expect(await fits(page)).toBe(ran + 1);
  expect(await cpu.evaluate(marked)).toBe(all);

  // A page in another theme comes up whole, in that theme.
  await put(screen);
  await expect.poll(() => looks(page)).toBe(cyberspec);
  await page.getByRole("button", { name: "Two" }).click();
  await expect(page.locator('[data-card="cpu-2"] .body[data-fitted]')).toHaveCount(1);
  expect(await looks(page, "cpu-2")).toBe(anime);

  // What a theme can't be is left out, and nothing of it runs or asks anybody for anything.
  await page.getByRole("button", { name: "Odd" }).click();
  await expect(page.locator('[data-card="cpu-3"] .body[data-fitted]')).toHaveCount(1);
  await expect.poll(() => said.some((line) => line.includes("Invalid font fake.woff2"))).toBe(true);
  await expect.poll(() => said.some((line) => line.includes("Invalid image bad.png"))).toBe(true);
  for (const name of Object.keys(wicked))
    expect(said.filter((line) => line.includes(`The drawing ${name} isn't drawn`)).length, name).toBeGreaterThan(0);
  const drawn = await page.locator(".back").evaluate((node) => {
    const all = [...node.shadowRoot.querySelectorAll("svg")];
    return {
      count: all.length,
      ids: new Set(all.map((one) => one.querySelector("clipPath").id)).size,
      isOwn: all.every((one) =>
        one.querySelector("[clip-path]").getAttribute("clip-path").includes(one.querySelector("clipPath").id),
      ),
      ran: window.ran,
    };
  });
  expect(drawn).toEqual({ count: 2, ids: 2, isOwn: true, ran: undefined });
  expect(said.filter((line) => /^error|Content Security Policy|Refused/.test(line))).toEqual([]);
  expect(outside).toEqual([]);

  // 200 times another theme, and nothing is left of those.
  await page.getByRole("button", { name: "One" }).click();
  const client = await page.context().newCDPSession(page);
  const left = async () => {
    await client.send("HeapProfiler.collectGarbage");
    const { metrics } = await client.send("Performance.getMetrics");
    const metric = (name) => metrics.find((one) => one.name === name).value;
    const own = await page.evaluate(() => ({
      sheets: document.querySelector(".host").shadowRoot.adoptedStyleSheets.length,
      fonts: [...document.fonts].length,
    }));
    return { ...own, nodes: metric("Nodes"), listeners: metric("JSEventListeners") };
  };
  /** Once it stands still: what goes is taken away some time later, and later still on a busy PC. */
  const settledLeft = async () => {
    let last;
    await expect
      .poll(
        async () => {
          const before = JSON.stringify(last);
          last = await left();
          return JSON.stringify(last) === before;
        },
        { intervals: [500] },
      )
      .toBe(true);
    return last;
  };
  await client.send("Performance.enable");
  const wear = ["mine/anime", { use: "mine/cyberspec", palette: "ice" }, "sidegrid/classic", "mine/cyberspec"];
  const change = async (i) => {
    const before = await looks(page);
    await put({ ...screen, theme: wear[i % wear.length], title: `Desk ${i}` });
    await expect.poll(() => looks(page)).not.toBe(before);
  };
  for (let i = 0; i < wear.length; i++) await change(i);
  const before = await settledLeft();
  for (let i = 0; i < 200; i++) await change(i);
  const after = await settledLeft();
  expect([after.sheets, after.fonts]).toEqual([before.sheets, before.fonts]);
  // Of these only more is something that is kept: fewer is what was still waiting to go at the first count.
  for (const what of ["nodes", "listeners"]) expect(after[what], what).toBeLessThanOrEqual(before[what]);
  expect(await fits(page)).toBeGreaterThan(ran);
});

/** A display of its own for a test, that shows the page of this theme when it starts. */
async function displayOf(page, theme) {
  await page.setViewportSize(screen.size);
  await put({ ...screen, theme, pages: screen.pages.slice(0, 1) });
  await page.goto(pc.server.display());
  const code = await page.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  await pc.letIn(code, "Tablet", "mine/desk");
}

// Good test, it found this: a bold font that came late held back the regular one.
test("a bold font that comes late has all sizes found again", async ({ page }) => {
  let come;
  const waits = new Promise((done) => {
    come = done;
  });
  await page.route("**/fonts/nunito-800.woff2?*", async (route) => {
    await waits;
    await route.continue();
  });
  await displayOf(page, "mine/anime");
  // The page doesn't wait for it: the text is in the other face of the same font.
  await expect.poll(() => looks(page)).toContain("sidegrid-");
  await settled(page);
  const ran = await fits(page);
  come();
  await expect.poll(() => fits(page)).toBe(ran + 1);
});

test("a theme that comes late is worn, also while its font can't be had", async ({ page }) => {
  await page.route("**/api/themes/mine/anime?*", async (route) => {
    const answer = await route.fetch();
    await new Promise((done) => setTimeout(done, 1500));
    await route.fulfill({ response: answer });
  });
  await page.route("**/themes/mine/anime/fonts/**", (route) => route.fulfill({ status: 503 }));
  await displayOf(page, "sidegrid/classic");
  await expect(page.locator('[data-card="cpu"] .body[data-fitted]')).toHaveCount(1);
  const classic = await looks(page);
  await put({ ...screen, theme: "mine/anime" });
  await expect.poll(() => looks(page)).not.toBe(classic);
});

test("a theme or a screen that isn't what it should be leaves no display blank", async ({ page }) => {
  const chain = Object.fromEntries(Array.from({ length: 20_000 }, (_, i) => [`my-${i}`, `my-${i + 1}`]));
  const box = (box) => ({ styles: { card: { box } } });
  const wrongs = [
    { styles: null },
    { styles: { card: { vary: 5 } } },
    { palettes: {}, styles: 5 },
    box({ shadow: [null] }),
    { colors: { ...odd.colors, ...chain } },
    { fonts: [null, 5] },
  ];
  let [wrong, isBroken, given] = [wrongs[0], false, 0];
  await page.route("**/api/themes/mine/odd?*", async (route) => {
    // The page was loaded again before it was here, or the test has ended: nobody waits for this one.
    const answer = await route.fetch().catch(() => undefined);
    const whole = await answer?.json().catch(() => undefined);
    if (!whole) return;
    await route.fulfill({ response: answer, json: { ...whole, theme: { ...whole.theme, ...wrong } } });
    given++;
  });
  await page.route("**/api/screen", async (route) => {
    const answer = await route.fetch();
    const own = await answer.json();
    if (isBroken) own.screen.grid = null;
    await route.fulfill({ response: answer, json: own });
  });
  const fitted = page.locator('[data-card="cpu"] .body[data-fitted]');
  await displayOf(page, "mine/odd");
  for (wrong of wrongs) {
    const before = given;
    await page.reload();
    await expect.poll(() => given).toBeGreaterThan(before);
    await expect(fitted, JSON.stringify(wrong).slice(0, 80)).toHaveCount(1);
  }

  // What nobody thought of is said, and the next screen is drawn again.
  isBroken = true;
  await put({ ...screen, theme: "mine/odd", title: "Broken" });
  await expect(page.getByText("Can't show page. Check the screen in Studio.")).toBeVisible();
  isBroken = false;
  await put({ ...screen, theme: "sidegrid/classic" });
  await expect(fitted).toHaveCount(1);
});
