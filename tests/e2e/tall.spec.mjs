import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";

// The arrangements for tall cards leave out nothing that the list has.
const built = (name) => JSON.parse(readFileSync(`builtin/widgets/${name}/widget.json`, "utf8"));
const widgets = { "sidegrid/drives": built("drives"), "sidegrid/agenda": built("agenda") };
const drives = Array.from({ length: 12 }, (_, i) => ({
  key: `d${i}`,
  name: `Drive ${i}`,
  load: 80 - i,
  free: 1e11,
  used: 4e11,
  total: 1e12,
  temp: 41,
  format: "NTFS",
}));
const event = { key: "a", title: "Harbour festival", day: "2026-12-30", start: "20:30", end: "22:00", place: "Pier" };
const text = { type: "text" };
const known = {
  drives: { type: "list", key: "key", fields: { name: text, format: text, load: { unit: "%", max: 100 } } },
  "calendar.events": { type: "list", key: "key", fields: { title: text, start: text, end: text, place: text } },
};
const card = (id, widget, x, more) => ({ id, widget: `sidegrid/${widget}`, at: [x, 0, 1, 1], ...more });
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 1240, height: 416 },
  grid: { columns: 4, rows: 1, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [
    {
      id: "one",
      title: "One",
      cards: [
        card("tall", "drives", 0),
        card("format", "drives", 1, { settings: { format: true } }),
        card("list", "drives", 2, { layout: "view", settings: { format: true } }),
        card("agenda", "agenda", 3, { hide: ["day"] }),
      ],
    },
  ],
};

test("a tall card has a row for every drive the list has one for, and times also without days", async ({ page }) => {
  const pc = await madeUpDisplay({ screen, widgets, known, values: { drives, "calendar.events": [event] } });
  try {
    await page.setViewportSize(screen.size);
    await page.goto(pc.address);
    const names = (id) => page.locator(`[data-card="${id}"] .item .text:visible`, { hasText: /^Drive \d+$/ });
    await expect(names("tall")).toHaveCount(12);
    const listed = await names("list").count();
    expect(listed).toBeGreaterThan(2);
    await expect(names("format")).toHaveCount(listed);
    const texts = page.locator('[data-card="agenda"] .item .text:visible');
    await expect(texts.filter({ hasText: "20:30" })).toHaveCount(1);
    await expect(texts.filter({ hasText: "30" })).toHaveCount(1);
  } finally {
    await pc.remove();
  }
});
