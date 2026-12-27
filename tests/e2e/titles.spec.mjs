import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";

// Widgets without a line for a title of their own, whose content takes the room that is left.
const built = (name) => JSON.parse(readFileSync(`builtin/widgets/${name}/widget.json`, "utf8"));
const widgets = {
  "sidegrid/buttons": built("buttons"),
  "sidegrid/page-keys": built("page-keys"),
  "sidegrid/month": built("month"),
};
const cardsOf = (more) => [
  { id: "buttons", widget: "sidegrid/buttons", at: [0, 0, 1, 1], ...more },
  { id: "keys", widget: "sidegrid/page-keys", at: [1, 0, 1, 1], ...more },
  { id: "month", widget: "sidegrid/month", at: [2, 0, 1, 1], ...more },
];
const pagesOf = (more) => [
  { id: "one", title: "One", cards: cardsOf(more) },
  { id: "two", title: "Two", cards: [] },
];
const screenOf = (more, height) => ({
  format: 1,
  title: "Desk",
  size: { width: 960, height },
  grid: { columns: 3, rows: 1, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: pagesOf(more),
});

/** The words that can be seen under the title, card by card. */
const wordsOn = (page) =>
  page.locator(".host").evaluate((host) =>
    [...host.shadowRoot.querySelectorAll(".card")].map((card) => {
      const { bottom } = card.getBoundingClientRect();
      const texts = [...card.querySelectorAll(".body :is(.text, .number)")].filter((node) => {
        const box = node.getBoundingClientRect();
        return !node.closest(".heading") && node.checkVisibility() && box.height > 2 && box.bottom <= bottom + 1;
      });
      return texts.map((node) => node.textContent);
    }),
  );
const titles = (page) => page.locator('.heading:visible [data-part="title"], .heading:visible .text');

for (const [size, height] of [
  ["low", 130],
  ["usual", 300],
  ["tall", 640],
])
  test(`a title takes nothing of a widget that has no line for one, on a ${size} card`, async ({ page }) => {
    const pc = await madeUpDisplay({ screen: screenOf({}, height), widgets, known: {}, values: {} });
    const failed = [];
    page.on("pageerror", (error) => failed.push(error.message));
    page.on("console", (message) => message.type() === "error" && failed.push(message.text()));
    try {
      await page.setViewportSize({ width: 960, height });
      await page.goto(pc.address);
      await expect(page.locator(".body[data-fitted]")).toHaveCount(3);
      const before = await wordsOn(page);
      for (const words of before) expect(words.length).toBeGreaterThan(0);
      // As somebody types it in Edit: the cards are there already.
      pc.put({ screen: screenOf({ title: "Mine" }, height) });
      await expect(page.locator(".body[data-titled][data-fitted]")).toHaveCount(3);
      await expect.poll(() => wordsOn(page)).toEqual(before);
      if (height >= 300) await expect(titles(page)).toHaveText(["Mine", "Mine", "Mine"]);
      expect(failed).toEqual([]);
    } finally {
      await pc.remove();
    }
  });

test("a title stays on a small card as long as something of the widget has room under it", async ({ page }) => {
  const cards = [
    { id: "a", widget: "sidegrid/value", at: [0, 0, 1, 1], title: "Mine", settings: { value: "made.one" } },
  ];
  const small = {
    ...screenOf({}, 126),
    size: { width: 166, height: 126 },
    grid: { columns: 1, rows: 1, gap: 8, pad: 8 },
  };
  const pc = await madeUpDisplay({
    screen: { ...small, pages: [{ id: "one", title: "One", cards }] },
    widgets: { "sidegrid/value": built("value") },
    known: { "made.one": { unit: "%", max: 100 } },
    values: { "made.one": 42 },
  });
  try {
    await page.setViewportSize(small.size);
    await page.goto(pc.address);
    await expect(page.locator(".body[data-titled][data-fitted]")).toHaveCount(1);
    await expect(titles(page)).toHaveText(["Mine"]);
    await expect(page.locator('[data-part="number"]:visible').first()).toHaveText("42");
  } finally {
    await pc.remove();
  }
});
