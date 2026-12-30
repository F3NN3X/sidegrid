import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";

const text = (words) => ({ format: 1, title: words, icon: "home", view: { text: words } });
const when = { value: "made.on", is: true };

test("a card is only there while its value says so, and one beside it takes its place until then", async ({ page }) => {
  // Its clock is the test's, so nobody waits for the seconds a card stays.
  await page.clock.install();
  const cards = [
    { id: "always", widget: "mine/always", at: [0, 0, 1, 1] },
    { id: "closes", widget: "mine/closes", at: [1, 0, 1, 1], when, closes: true },
    { id: "wide", widget: "mine/always", at: [0, 1, 1, 1] },
    { id: "keeps", widget: "mine/closes", at: [1, 1, 1, 1], when },
  ];
  const display = await madeUpDisplay({
    screen: {
      format: 1,
      title: "Desk",
      size: { width: 600, height: 300 },
      grid: { columns: 2, rows: 2, gap: 8, pad: 8 },
      theme: "sidegrid/classic",
      pages: [{ id: "one", title: "One", cards }],
    },
    widgets: { "mine/always": text("Always"), "mine/closes": text("Now and then") },
    known: { "made.on": { type: "bool" } },
    values: { "made.on": false },
  });
  const cardOf = (id) => page.locator(`[data-card="${id}"]`);
  const wide = async (id) => (await cardOf(id).boundingBox())?.width;
  try {
    await page.goto(display.address);
    await expect(cardOf("always")).toBeVisible();
    await expect(cardOf("closes")).toHaveCount(0);
    await expect(cardOf("keeps")).toHaveCount(0);
    const [all, half] = [await wide("always"), await wide("wide")];
    expect(all).toBeGreaterThan(half * 1.9);

    display.set({ "made.on": true });
    await expect(cardOf("closes")).toBeVisible();
    await expect(cardOf("keeps")).toBeVisible();
    await expect.poll(() => wide("always")).toBe(half);

    // It isn't so for a moment only: nothing moves.
    display.set({ "made.on": false });
    await page.clock.runFor(3000);
    display.set({ "made.on": true });
    await page.clock.runFor(4000);
    await expect(cardOf("closes")).toBeVisible();

    display.set({ "made.on": false });
    await expect
      .poll(async () => {
        await page.clock.runFor(1000);
        return cardOf("closes").count();
      })
      .toBe(0);
    await expect(cardOf("keeps")).toHaveCount(0);
    expect(await wide("always")).toBe(all);
  } finally {
    await display.remove();
  }
});

test("what lies beside a card that waits is never seen moving because its value comes later", async ({ page }) => {
  const card = (id, at, more) => ({ id, widget: "mine/always", at, ...more });
  const paged = (id, value) => {
    const waits = { when: { value, is: true }, closes: true };
    return { id, title: id, cards: [card(`${id}-beside`, [0, 0, 1, 1]), card(`${id}-waits`, [1, 0, 1, 1], waits)] };
  };
  const display = await madeUpDisplay({
    screen: {
      format: 1,
      title: "Desk",
      size: { width: 600, height: 300 },
      grid: { columns: 2, rows: 1, gap: 8, pad: 8 },
      theme: "sidegrid/classic",
      pages: [paged("one", "made.on"), paged("two", "made.other")],
    },
    widgets: { "mine/always": text("Always") },
    known: { "made.on": { type: "bool" }, "made.other": { type: "bool" } },
    values: { "made.on": true, "made.other": true },
    slow: 300,
  });
  // How wide each was in any frame.
  await page.addInitScript(() => {
    window.widths = {};
    const look = () => {
      const root = document.querySelector(".host")?.shadowRoot;
      for (const node of root?.querySelectorAll('[data-card$="-beside"]') ?? []) {
        const own = window.widths[node.dataset.card] ?? [];
        window.widths[node.dataset.card] = own;
        if (!own.includes(node.offsetWidth)) own.push(node.offsetWidth);
      }
      requestAnimationFrame(look);
    };
    look();
  });
  const cardOf = (id) => page.locator(`[data-card="${id}"]`);
  try {
    await page.goto(display.address);
    await expect(cardOf("one-waits")).toBeVisible();
    // Only the page is another: the value of its card is known by now.
    display.show("two");
    await expect(cardOf("two-waits")).toBeVisible();
    display.leave();
    await expect(page.getByText("Not connected.")).toBeVisible();
    display.back();
    await expect(page.getByText("Not connected.")).toHaveCount(0);
    display.show("one");
    await expect(cardOf("one-waits")).toBeVisible();
    const widths = await page.evaluate(() => window.widths);
    expect(widths["one-beside"]).toHaveLength(1);
    expect(widths["two-beside"]).toEqual(widths["one-beside"]);
  } finally {
    await display.remove();
  }
});

test("a screen that couldn't be read is read again while the connection goes on", async ({ page }) => {
  let no = 1;
  const display = await madeUpDisplay({
    screen: {
      format: 1,
      title: "Desk",
      size: { width: 600, height: 300 },
      grid: { columns: 1, rows: 1 },
      theme: "sidegrid/classic",
      pages: [{ id: "one", title: "One", cards: [{ id: "a", widget: "mine/a", at: [0, 0, 1, 1] }] }],
    },
    widgets: { "mine/a": text("There") },
    known: {},
    values: {},
    serves: ({ url }, answer) => {
      if (url !== "/api/screen" || no-- <= 0) return false;
      answer.writeHead(503).end();
      return true;
    },
  });
  try {
    await page.goto(display.address);
    await expect(page.locator('[data-card="a"]')).toBeVisible({ timeout: 10_000 });
    // The same for one that takes the place of what is shown.
    no = 1;
    display.put({ widgets: { "mine/a": text("Another") } });
    await expect(page.getByText("Another")).toBeVisible({ timeout: 10_000 });
  } finally {
    await display.remove();
  }
});
