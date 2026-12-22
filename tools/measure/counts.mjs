// What has to stay flat, and how often a page is laid out for its sizes.
import { madeUpDisplay } from "../../tests/e2e/made-up-display.mjs";
import { frames, opened, pause } from "./page.mjs";

/** How often the values change while what a page holds is counted, and how often before that. */
const [CHANGES, FIRST_CHANGES] = [600, 100];
/** Meters come this often, in ms. */
const FAST = 50;

const many = Array.from({ length: 20 }, (_, i) => `made.v${i}`);
const meters = Array.from({ length: 8 }, (_, i) => `made.loud${i}`);
const mine = (view) => ({ format: 1, title: "Mine", icon: "cpu", view });
const card = (id, at) => ({ id, widget: `mine/${id}`, at });
const row = (i, load) => ({ id: `r${i}`, name: `Example ${i}`, load });
const line = [{ text: "{item.name}", grow: 1 }, { number: "item.load" }];

const made = {
  screen: {
    format: 1,
    title: "Made up",
    size: { width: 1920, height: 550 },
    grid: { columns: 3, rows: 1, gap: 8, pad: 8 },
    theme: "sidegrid/classic",
    pages: [
      {
        id: "one",
        title: "One",
        cards: [card("rows", [0, 0, 1, 1]), card("many", [1, 0, 1, 1]), card("loud", [2, 0, 1, 1])],
      },
    ],
  },
  widgets: {
    "mine/rows": mine({ repeat: "made.rows", sort: "-item.load", grow: 1, as: { row: line } }),
    "mine/many": mine({ col: many.map((stat) => ({ stat, label: "Example" })) }),
    "mine/loud": mine({ row: meters.map((meter) => ({ meter, upright: true, grow: 1 })) }),
  },
  known: {
    "made.rows": { type: "list", key: "id", fields: { name: { type: "text" }, load: { unit: "%", max: 100 } } },
    ...Object.fromEntries(many.map((name) => [name, { unit: "%", max: 100 }])),
    ...Object.fromEntries(meters.map((name) => [name, { type: "meter" }])),
  },
  values: {},
};

const loud = (i) =>
  Object.fromEntries(meters.map((name, at) => [name, { left: (i * 7 + at * 9) % 100, right: (i * 5) % 100 }]));
/** Every value is another, and rows come, go and change places. */
const changed = (i) => ({
  ...Object.fromEntries(many.map((name, at) => [name, (i * 3 + at) % 100])),
  ...loud(i),
  "made.rows": Array.from({ length: 6 + (i % 4) }, (_, at) => row((at + i) % 12, (at * 17 + i * 13) % 100)),
});

/** What a page holds, after what nobody needs any more was thrown away. */
async function held({ page, devtools, metrics }) {
  await devtools.send("HeapProfiler.collectGarbage");
  const { JSEventListeners, Nodes, JSHeapUsedSize } = await metrics();
  const clocks = await page.evaluate(() => window.clocks());
  return { listeners: JSEventListeners, nodes: Nodes, clocks, "memory, MB": JSHeapUsedSize / 1024 / 1024 };
}

/** What a page holds before and after many changes, and what its meters cost. */
export async function changes(browser, first) {
  const display = await madeUpDisplay({ ...made, values: changed(0) });
  const one = await opened(browser, display.address, { first });
  const change = async (from, to) => {
    for (let i = from; i < to; i++) {
      display.set(changed(i));
      await pause(10);
    }
    await frames(one.page);
  };
  await change(1, FIRST_CHANGES);
  const before = await held(one);
  await change(FIRST_CHANGES, FIRST_CHANGES + CHANGES);
  const after = await held(one);
  await pause(1000);
  const quiet = await one.metrics();
  const seconds = 5;
  for (let i = 0; i < (seconds * 1000) / FAST; i++) {
    display.set(loud(i));
    await pause(FAST);
  }
  const moved = await one.metrics();
  await one.context.close();
  await display.remove();
  const cost = {
    "work, ms a second": ((moved.TaskDuration - quiet.TaskDuration) * 1000) / seconds,
    layouts: moved.LayoutCount - quiet.LayoutCount,
  };
  return { before, after, meters: cost };
}

/** How often a page is laid out for nine cards that were never there, and for one that is another card now. */
export async function layouts(browser, now) {
  const [cards, empty] = now.screens.heavy.pages;
  const screen = { ...now.screens.heavy, title: "Counts", pages: [empty, cards] };
  await now.save("counts", screen);
  const one = await opened(browser, await now.letIn("counts"), { first: now.first.replace("[data-fits]", "") });
  const { page, metrics } = one;
  await pause(2000);
  /** The page is laid out for a value too when it is written: those are few in this short time. */
  const during = async (act, done) => {
    await frames(page);
    const before = (await metrics()).LayoutCount;
    await act();
    await page.waitForFunction(done, undefined, { polling: "raf" });
    return (await metrics()).LayoutCount - before;
  };
  const nine = await during(
    () => page.getByRole("button", { name: "Heavy" }).click(),
    () =>
      document.querySelector(".host").shadowRoot.querySelectorAll(".card:not([data-pinned]) .body[data-fitted]")
        .length === 9,
  );
  await pause(3000);
  const others = cards.cards.map((card) => (card.id === "cpu" ? { ...card, title: "Another title" } : card));
  const changedCard = await during(
    () => now.save("counts", { ...screen, pages: [empty, { ...cards, cards: others }] }),
    () =>
      document
        .querySelector(".host")
        .shadowRoot.querySelector('[data-card="cpu"]')
        .textContent.includes("Another title"),
  );
  await one.context.close();
  return { "nine cards from nothing": nine, "one changed card": changedCard };
}
