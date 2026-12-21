import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";

const row = (id, load) => ({ id, name: `Example ${id}`, load });
const card = (id, widget, at, more) => ({ id, widget, at, ...more });
const many = Array.from({ length: 50 }, (_, i) => `made.v${i}`);
const mine = (view) => ({ format: 1, title: "Mine", icon: "cpu", view });

const screen = {
  format: 1,
  title: "Desk",
  size: { width: 1600, height: 900 },
  grid: { columns: 10, rows: 8, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [
    {
      id: "one",
      title: "One",
      cards: [
        card("rows", "mine/rows", [0, 0, 3, 3]),
        card("table", "mine/table", [3, 0, 3, 3]),
        card("loud", "mine/loud", [6, 0, 2, 3]),
        card("most", "mine/most", [8, 0, 2, 3], { title: "Its own title", colors: { card: "#402020" } }),
        ...many.map((value, i) =>
          card(`v${i}`, "sidegrid/value", [i % 10, 3 + Math.floor(i / 10), 1, 1], { settings: { value } }),
        ),
      ],
    },
  ],
};
const line = [{ text: "{item.name}", grow: 1 }, { number: "item.load" }];
const widgets = {
  "mine/rows": mine({ repeat: "made.rows", sort: "-item.load", grow: 1, as: { row: line } }),
  "mine/table": mine({ table: "made.rows", grow: 1, columns: line.map((cell) => ({ cell })) }),
  "mine/loud": mine({ meter: "made.loud", upright: true, grow: 1 }),
  "mine/most": mine({ col: [{ heading: "Most" }, { number: "made.v0@max" }] }),
  "sidegrid/value": mine({ number: "{set.value}" }),
};
widgets["sidegrid/value"].settings = [{ type: "value", id: "value", title: "Value" }];
const known = {
  "made.rows": { type: "list", key: "id", fields: { name: { type: "text" }, load: { unit: "%", max: 100 } } },
  "made.loud": { type: "meter" },
  ...Object.fromEntries(many.map((name) => [name, { unit: "%", max: 100, history: true }])),
};
const history = { "made.v0": { name: "made.v0", from: 0, to: 1, step: 1, points: [], min: 3, mean: 40, max: 88 } };

let pc;
test.beforeEach(async () => {
  const values = { "made.rows": [row("a", 10), row("b", 20), row("c", 30)], "made.loud": { left: 10, right: 10 } };
  for (const name of many) values[name] = 1;
  pc = await madeUpDisplay({ screen, widgets, known, values, history });
});
test.afterEach(() => pc.remove());

const rowsOf = (page, id) => page.locator(`[data-card="${id}"] .item`);
const fits = (page) => page.locator(".host").getAttribute("data-fits");

test("a row that comes, goes or moves leaves the others as they are", async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  await page.goto(pc.address);
  const names = (id) => rowsOf(page, id).locator('.text[data-part="text"]');
  await expect(names("rows")).toHaveText(["Example c", "Example b", "Example a"]);
  await expect(names("table")).toHaveText(["Example a", "Example b", "Example c"]);
  // What a card says of itself, and the most there was.
  await expect(page.locator('[data-card="most"] .heading')).toHaveText("Its own title");
  const most = page.locator('[data-card="most"] [data-part="number"]').first();
  await expect(most).toHaveText("88");
  // A peak stays when it is over.
  pc.set({ "made.v0": 95 });
  await expect(most).toHaveText("95");
  pc.set({ "made.v0": 5 });
  await expect(page.locator('[data-card="v0"] [data-part="number"]').first()).toHaveText("5");
  await expect(most).toHaveText("95");

  /** Each row is called by the name it had when it was drawn. */
  const call = (all) => {
    for (const node of all) node.called = node.textContent;
  };
  const called = (all) => all.map((node) => node.called?.match(/Example (.)/)[1] ?? "new");
  for (const id of ["rows", "table"]) await rowsOf(page, id).evaluateAll(call);
  const before = await fits(page);
  pc.set({ "made.rows": [row("c", 5), row("a", 50), row("b", 20)] });
  await expect(names("rows")).toHaveText(["Example a", "Example b", "Example c"]);
  expect(await rowsOf(page, "rows").evaluateAll(called)).toEqual(["a", "b", "c"]);
  await expect(names("table")).toHaveText(["Example c", "Example a", "Example b"]);
  expect(await rowsOf(page, "table").evaluateAll(called)).toEqual(["c", "a", "b"]);
  expect(await fits(page)).toBe(before);

  pc.set({ "made.rows": [row("d", 30), row("a", 50), row("c", 5)] });
  await expect(names("rows")).toHaveText(["Example a", "Example d", "Example c"]);
  expect(await rowsOf(page, "rows").evaluateAll(called)).toEqual(["a", "new", "c"]);
  await expect(names("table")).toHaveText(["Example d", "Example a", "Example c"]);
  expect(await rowsOf(page, "table").evaluateAll(called)).toEqual(["new", "a", "c"]);
  pc.set({ "made.rows": [] });
  await expect(page.locator('[data-card="rows"]').getByText("Nothing to show")).toBeVisible();
});

test("neither values nor a meter find a size again", async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  await page.goto(pc.address);
  const last = page.locator('[data-card="v49"] [data-part="number"]').first();
  await expect(last).toHaveText("1");
  await expect(page.locator('[data-card="most"] [data-part="number"]').first()).toHaveText("88");
  const devtools = await page.context().newCDPSession(page);
  await devtools.send("Performance.enable");
  const layouts = async () => {
    const { metrics } = await devtools.send("Performance.getMetrics");
    return metrics.find(({ name }) => name === "LayoutCount").value;
  };
  const before = await fits(page);
  pc.set(Object.fromEntries(many.map((name, i) => [name, 50 + i])));
  await expect(last).toHaveText("99");
  expect(await fits(page)).toBe(before);

  // Louder and louder for two seconds, 20 times a second. It moves, and nothing on the page is laid out for it.
  const fill = page.locator('[data-card="loud"] [data-part="bar-fill"]').first();
  // What the values above asked for is drawn first.
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
  const had = await layouts();
  expect(had).toBeGreaterThan(0);
  for (let i = 1; i <= 40; i++) {
    pc.set({ "made.loud": { left: i * 2, right: 100 - i } });
    await new Promise((done) => setTimeout(done, 50));
  }
  // A slow PC is still busy with what came before.
  const caughtUp = expect.poll(() => fill.evaluate((node) => node.style.transform), { timeout: 45_000 });
  await caughtUp.toBe("translateY(20%)");
  expect(await layouts()).toBe(had);
  expect(await fits(page)).toBe(before);
});
