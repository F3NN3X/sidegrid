import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";

const card = (id, widget, at, more) => ({ id, widget: `mine/${widget}`, at, ...more });
const mine = (view, more) => ({ format: 1, title: "Mine", icon: "cpu", view, ...more });
const line = [{ text: "{item.name}", grow: 1 }, { number: "item.temp" }];
const tile = { col: [{ number: "item.temp", size: "XXL" }], box: "tile" };
/** A tile for each row, with a touch that puts four of them side by side. */
const tiles = (c) =>
  mine(
    {
      col: [
        { col: [{ text: "Four" }], tap: { remember: { c: 4 } } },
        { repeat: "made.rows", across: "my.c", fill: true, gap: 4, grow: 1, as: tile },
      ],
    },
    { my: { c } },
  );
const widgets = {
  "mine/table": mine({ table: "made.rows", grow: 1, columns: line.map((cell) => ({ cell })) }),
  "mine/list": mine(
    { repeat: "made.rows", gap: 6, wide: 40, grow: 1, as: { row: line } },
    { needs: "made.on", idle: "Off" },
  ),
  "mine/value": mine({ number: "made.v" }),
  "mine/hot": mine({
    repeat: "made.rows",
    grow: 1,
    as: { col: [{ row: line }, { text: "It is hot now", if: { value: "item.temp", above: 50 } }] },
  }),
  "mine/late": mine({
    repeat: "made.rows",
    grow: 1,
    as: { col: [{ row: line }, { row: [{ text: "Late", grow: 1 }, { number: "made.late" }], if: "made.late" }] },
  }),
  // As high as what is in it, and then what grows has no height of its own to begin with.
  "mine/grown": mine({
    repeat: "made.rows",
    as: { col: [{ text: "{item.name}" }, { row: line, grow: 1 }, { text: "Under it", grow: 1 }], box: "tile" },
  }),
  "mine/chat": mine({ repeat: "made.chat", grow: 1, as: { text: "{item.text}", lines: 6 } }),
  "mine/feed": JSON.parse(readFileSync("builtin/widgets/chat-feed/widget.json", "utf8")),
  "mine/turns": mine({
    table: "made.rows",
    grow: 1,
    overflow: "turn",
    every: 1,
    columns: line.map((cell, i) => ({ cell, head: ["Name", "Now"][i] })),
  }),
  "mine/talk": mine({
    table: "chat",
    grow: 1,
    columns: [{ cell: { text: "{item.name}" } }, { cell: { text: "{item.text}", lines: 3 } }],
  }),
  "mine/one": tiles(1),
  "mine/four": tiles(4),
};
const pages = [
  { id: "one", title: "One", cards: [card("table", "table", [0, 0, 1, 1]), card("list", "list", [1, 0, 1, 1])] },
  { id: "two", title: "Two", cards: [card("value", "value", [0, 0, 1, 1])] },
  { id: "rows", title: "Rows", cards: [card("hot", "hot", [0, 0, 1, 1]), card("chat", "chat", [1, 0, 1, 1])] },
  { id: "late", title: "Late", cards: [card("late", "late", [0, 0, 1, 1])] },
  { id: "grown", title: "Grown", cards: [card("grown", "grown", [0, 0, 1, 1])] },
  { id: "tiles", title: "Tiles", cards: [card("a", "one", [0, 0, 1, 1]), card("b", "four", [1, 0, 1, 1])] },
];
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 800, height: 300 },
  grid: { columns: 2, rows: 1, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages,
};
const UNITS = { temperature: "C", wind: "m/s", clock: "24", showSeconds: true, date: "en-GB" };
const known = {
  "made.rows": { type: "list", key: "id", fields: { name: { type: "text" }, temp: { unit: "°C", max: 100 } } },
  "made.chat": { type: "list", key: "id", fields: { text: { type: "text" } } },
  chat: {
    type: "list",
    key: "id",
    fields: { name: { type: "text" }, text: { type: "text" }, at: { type: "time" } },
  },
  "chat.channel": { type: "text" },
  "made.on": { type: "bool" },
  "made.v": { unit: "%", max: 100 },
  "made.late": { unit: "%", max: 100 },
};
const rows = (...temps) => temps.map((temp, i) => ({ id: `r${i}`, name: `Example ${i}`, temp }));
const chat = (...long) =>
  Array.from({ length: 30 }, (_, i) => ({
    id: `m${i}`,
    text: long.includes(i) ? "A long message. ".repeat(9) : "Short",
  }));

let pc;
let failed;
test.beforeEach(async ({ page }) => {
  const values = { "made.rows": rows(10, 20, 30, 40), "made.chat": chat(), "made.on": true, "made.v": 7 };
  pc = await madeUpDisplay({ screen, widgets, known, values });
  failed = [];
  page.on("pageerror", (error) => failed.push(error.message));
  page.on("console", (message) => message.type() === "error" && failed.push(message.text()));
  await page.setViewportSize(screen.size);
  await page.goto(pc.address);
  await expect(page.locator('[data-card="table"] .item')).toHaveCount(4);
});
test.afterEach(async () => {
  await pc.remove();
  expect(failed).toEqual([]);
});

const fits = (page) => page.locator(".host").getAttribute("data-fits");
const sizeOf = (page, id) => page.locator(`[data-card="${id}"] .body`).evaluate((node) => node.style.cssText);

test("a table and a list go and come back with their page, and stay in other units and at another scale", async ({
  page,
}) => {
  const numbers = (id) => page.locator(`[data-card="${id}"] .value:not(.room) > [data-part="number"]`);
  const both = async (all) => {
    for (const id of ["table", "list"]) await expect(numbers(id)).toHaveText(all);
  };
  await both(["10", "20", "30", "40"]);
  pc.show("two");
  await expect(numbers("value")).toHaveText("7");
  pc.show("one");
  await both(["10", "20", "30", "40"]);
  pc.put({ units: { ...UNITS, temperature: "F" } });
  await both(["50", "68", "86", "104"]);
  const [first, ...others] = pages;
  const smaller = { ...first, cards: first.cards.map((one) => ({ ...one, scale: 0.8 })) };
  const before = await sizeOf(page, "table");
  pc.put({ screen: { ...screen, pages: [smaller, ...others] } });
  await expect.poll(() => sizeOf(page, "table")).not.toBe(before);
  await both(["50", "68", "86", "104"]);
  pc.set({ "made.on": false });
  await expect(page.locator('[data-card="list"]')).toContainText("Off");
  pc.set({ "made.on": true, "made.rows": rows(10, 20, 30) });
  await both(["50", "68", "86"]);
});

/** How many rows can be seen, whether all of those are whole, and what is said of the others. */
const seen = (page, id) =>
  page.locator(`[data-card="${id}"] .list`).evaluate((list) => {
    const [body, more] = [list.querySelector(".rows"), list.querySelector(".more")];
    const bottom = body.getBoundingClientRect().bottom + 1;
    const shown = [...body.children].filter((row) => row.checkVisibility()).map((row) => row.getBoundingClientRect());
    return { shown: shown.length, whole: shown.filter((row) => row.bottom <= bottom).length, more: more.textContent };
  });
const whole = (shown, all) => ({ shown, whole: shown, more: `+${all - shown} more` });

// Good test, it found this: a page with a rail was not drawn whole.
test("a value in a row finds no size again, and a list shows as many rows as there is room for", async ({ page }) => {
  pc.show("rows");
  await expect(page.locator('[data-card="hot"] .item')).toHaveCount(4);
  const before = [await fits(page), await sizeOf(page, "hot"), await sizeOf(page, "chat")];
  for (let i = 0; i < 14; i++) {
    pc.set({ "made.rows": rows(10, 20, 30, i % 2 ? 40 : 60 + i) });
    await expect(page.locator('[data-card="hot"]').getByText("It is hot now")).toHaveCount(i % 2 ? 0 : 1);
  }
  const { shown } = await seen(page, "chat");
  expect(await seen(page, "chat")).toEqual(whole(shown, 30));
  pc.set({ "made.chat": chat(0, 1) });
  await expect.poll(async () => (await seen(page, "chat")).shown).toBeLessThan(shown);
  const now = await seen(page, "chat");
  expect(now).toEqual(whole(now.shown, 30));
  expect(now.shown).toBeGreaterThan(1);
  pc.set({ "made.chat": chat() });
  await expect.poll(() => seen(page, "chat")).toEqual(whole(shown, 30));
  expect([await fits(page), await sizeOf(page, "hot"), await sizeOf(page, "chat")]).toEqual(before);
});

test("a value that comes after its row has room, once", async ({ page }) => {
  pc.show("late");
  await expect(page.locator('[data-card="late"] .item')).toHaveCount(4);
  const before = await sizeOf(page, "late");
  pc.set({ "made.late": 5 });
  await expect.poll(() => sizeOf(page, "late")).not.toBe(before);
  const { shown, whole } = await seen(page, "late");
  expect(whole).toBe(shown);
  const [now, ran] = [await sizeOf(page, "late"), await fits(page)];
  pc.set({ "made.late": 100 });
  const late = page.locator('[data-card="late"]');
  await expect(late).toContainText("100");
  for (const value of [null, 30, null, 40]) {
    pc.set({ "made.late": value });
    await expect(late.getByText("Late").first()).toBeVisible({ visible: value !== null });
  }
  expect([await sizeOf(page, "late"), await fits(page)]).toEqual([now, ran]);
});

test("tiles in another number of columns have a size of their own", async ({ page }) => {
  pc.show("tiles");
  await expect(page.locator('[data-card="b"] .item')).toHaveCount(4);
  const wanted = await sizeOf(page, "b");
  const ran = Number(await fits(page));
  expect(await sizeOf(page, "a")).not.toBe(wanted);
  await page.locator('[data-card="a"]').getByText("Four").click();
  await expect.poll(async () => Number(await fits(page))).toBeGreaterThan(ran);
  expect(await sizeOf(page, "a")).toBe(wanted);
});

/** Only this card, in this room. */
async function alone(page, widget, [width, height]) {
  await page.setViewportSize({ width, height });
  const only = { id: "only", title: "Only", cards: [card("only", widget, [0, 0, 1, 1])] };
  const grid = { columns: 1, rows: 1, gap: 0, pad: 0 };
  pc.put({ screen: { ...screen, size: { width, height }, grid, pages: [only] } });
  pc.show("only");
  await expect(page.locator('[data-card="only"] .body[data-fitted]')).toHaveCount(1);
}
/** Messages of so many letters, the first one the newest. */
const messages = (...long) => ({
  "chat.channel": "example",
  chat: long.map((letters, i) => ({
    id: `m${i} ${letters}`,
    name: "Example",
    text: "A few words of it. ".repeat(20).slice(0, letters),
    at: 1_700_000_000_000 - i * 1000,
  })),
});
/** Whether a text ends in the middle of a line, or below the room of its list. */
const isCutThrough = (page) =>
  page.locator('[data-card="only"] .rows').evaluate((rows) => {
    const bottom = rows.getBoundingClientRect().bottom + 1.5;
    const texts = [...rows.querySelectorAll(".text")].filter((text) => text.checkVisibility());
    return texts.some((text) => {
      const lines = text.clientHeight / Number.parseFloat(getComputedStyle(text).lineHeight);
      return Math.abs(lines - Math.round(lines)) > 0.1 || text.getBoundingClientRect().bottom > bottom;
    });
  });

for (const room of [
  [220, 160],
  [260, 200],
  [300, 220],
  [360, 220],
  [360, 420],
])
  test(`what a message says never decides its size, and one is always seen, at ${room.join(" x ")}`, async ({
    page,
  }) => {
    const kinds = [
      [12, 12],
      [240, 240],
      [320, 12],
      [12, 320],
      [160, 160],
    ].map((kind) => messages(...kind));
    const sizes = new Set();
    const check = async () => {
      await expect(page.locator('[data-card="only"] .item')).toHaveCount(2);
      await expect(page.locator('[data-card="only"] .too-small')).toBeHidden();
      await expect.poll(() => isCutThrough(page)).toBe(false);
      expect((await seen(page, "only")).shown).toBeGreaterThan(0);
      sizes.add(await sizeOf(page, "only"));
    };
    for (const first of kinds) {
      pc.set(first);
      await page.reload();
      await alone(page, "feed", room);
      await check();
      for (const next of kinds) {
        pc.set(next);
        await expect(page.locator('[data-card="only"] .item .text[data-lines]').first()).toHaveText(next.chat[0].text);
        await check();
      }
    }
    expect(sizes.size).toBe(1);
  });

test("rows that take turns leave the head of their table its room", async ({ page }) => {
  pc.set({ "made.rows": rows(...Array.from({ length: 20 }, (_, i) => i + 10)) });
  for (const height of [120, 133, 146, 159, 172]) {
    await alone(page, "turns", [300, height]);
    await expect(page.locator('[data-card="only"] .item')).toHaveCount(20);
    const { shown, whole: all } = await page.locator('[data-card="only"] .rows').evaluate((node) => {
      const bottom = node.getBoundingClientRect().bottom + 1.5;
      const some = [...node.querySelectorAll(".item")].filter((row) => row.checkVisibility());
      return { shown: some.length, whole: some.filter((row) => row.getBoundingClientRect().bottom <= bottom).length };
    });
    expect(shown).toBeGreaterThan(0);
    expect(all).toBe(shown);
  }
});

/** The same messages, each with another text. */
const said = (...texts) => ({
  ...messages(...texts.map(() => 12)),
  chat: messages(...texts.map(() => 12)).chat.map((one, i) => ({ ...one, id: `m${i}`, text: texts[i] })),
});
const words = (letters) => "A few words of it. ".repeat(20).slice(0, letters);

test("rows that were hidden and say less now come back, as on a page that was loaded again", async ({ page }) => {
  const fresh = async (values) => {
    pc.set(values);
    await page.reload();
    await alone(page, "feed", [247, 333]);
    return (await seen(page, "only")).shown;
  };
  for (const [first, then] of [
    [messages(12, 240, 240), messages(12, 12, 12)],
    [said(words(12), words(240), words(240)), said(words(12), "Short", "Short")],
  ]) {
    const wanted = await fresh(then);
    expect(await fresh(first)).toBeLessThan(wanted);
    pc.set(then);
    await expect.poll(async () => (await seen(page, "only")).shown).toBe(wanted);
  }
});

test("a row that grows in each item of a list has room for what is in it", async ({ page }) => {
  pc.set({ "made.rows": rows(20, 30) });
  pc.show("grown");
  const item = page.locator('[data-card="grown"] .item').first();
  await expect(item.locator(".row")).toBeVisible();
  await expect(page.locator('[data-card="grown"] [data-sought]')).toHaveCount(0);
  await expect(page.locator('[data-card="grown"] .too-small')).toBeHidden();
  await expect(item.getByText("Under it")).toBeVisible();
});
