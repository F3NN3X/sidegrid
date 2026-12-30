import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";

const text = (words) => ({ format: 1, title: words, icon: "home", view: { text: words } });
const blocks = (words) => ({ ...text(words), view: { col: [{ text: words }, { blocks: "made.on", count: 5 }] } });
const when = { value: "made.on", is: true };

test("a card is only there while its value says so", async ({ page }) => {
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
  try {
    await page.goto(display.address);
    await expect(cardOf("always")).toBeVisible();
    await expect(cardOf("closes")).toHaveCount(0);
    await expect(cardOf("keeps")).toHaveCount(0);

    display.set({ "made.on": true });
    await expect(cardOf("closes")).toBeVisible();
    await expect(cardOf("keeps")).toBeVisible();

    // It isn't so for a moment only: the card stays.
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
    widgets: { "mine/a": blocks("There") },
    known: { "made.on": { type: "bool" } },
    values: { "made.on": true },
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
    display.put({ widgets: { "mine/a": blocks("Another") } });
    await expect(page.getByText("Another")).toBeVisible({ timeout: 10_000 });
    // It is the same card, and has no more boxes than before.
    await expect(page.locator(".blocks > i")).toHaveCount(5);
  } finally {
    await display.remove();
  }
});
