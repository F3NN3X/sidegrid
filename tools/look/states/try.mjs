import { button, LONG, range } from "../made-up.mjs";

const card = (id, at, settings, widget = id) => ({
  id,
  widget: `sidegrid/${widget}`,
  at,
  ...(settings && { settings }),
});
/** A bar with much on it: twelve widgets, one of them a long list, and one with keys. */
const cards = [
  card("glance", [0, 0, 12, 2]),
  card("system", [0, 2, 4, 6]),
  card("clock", [4, 2, 2, 3]),
  card("forecast", [4, 5, 2, 3]),
  card("history", [6, 2, 4, 6]),
  card("friends", [10, 2, 2, 10]),
  card("cpu", [0, 8, 2, 4]),
  card("gpu", [2, 8, 2, 4]),
  card("memory", [4, 8, 2, 4]),
  card("traffic", [6, 8, 2, 4]),
  card("drives", [8, 8, 1, 4]),
  { ...card("load", [9, 8, 1, 4], { value: "cpu.load" }, "value"), tap: { do: "timer.start", with: { minutes: 5 } } },
];
const screen = (title, pages, more) => ({
  format: 1,
  title,
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 12, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages,
  pinned: [{ id: "rail", edge: "left", size: 72, rail: [{ pages: true }] }],
  ...more,
});
const bar = screen("Bar", [
  { id: "main", title: "Main", icon: "home", cards },
  { id: "music", title: "Music", icon: "music", cards: [card("playing", [0, 0, 12, 12], undefined, "now-playing")] },
]);
const many = screen(
  `${LONG}.`.slice(0, 60),
  range(40).map((i) => ({
    id: `page-${i}`,
    title: `Page ${i + 1}`,
    cards: cards.map((one) => ({ ...one, id: `${one.id}-${i}` })),
  })),
);
const pinnedToo = screen("Pinned", [{ id: "main", title: "Main", cards: cards.slice(1, 9) }], {
  pinned: [{ id: "pin", widget: "sidegrid/uptime", at: [10, 0, 2, 2] }],
});

const drawn = (p) => p.locator('[data-card="glance"], [data-card="glance-0"], [data-card="cpu"]');
/** Its pictures come one after the other, and then their values. */
const settle = (p) => p.waitForTimeout(1500);
const pick = async (p, what, name) => {
  await button(p, what).click();
  await p.getByRole("menuitemradio", { name }).click();
  await settle(p);
};
const VALUES = "Preview with other data";
const SIZE = "Preview another size";
const asked = (name) => async (p) => {
  await pick(p, SIZE, name);
  await button(p, "Create copy at this size…").click();
  await p.waitForTimeout(3000);
};
const typed = async (p, width, height) => {
  await button(p, SIZE).click();
  await p.getByRole("menuitemradio", { name: "Custom size…" }).click();
  await p.getByLabel("Width (px)").fill(String(width));
  await p.getByLabel("Height (px)").fill(String(height));
  await p.getByRole("dialog").getByRole("button", { name: "Preview", exact: true }).click();
  await settle(p);
};
const preview = async (p) => {
  await button(p, "Preview").click();
  await settle(p);
};
const at = "edit/bar/main";
/** Those of this PC are nobody's business. */
const monitors = [
  { title: "Main monitor", width: 2560, height: 1440 },
  { title: LONG, width: 3440, height: 1440 },
];
const state = (name, more) => ({ name, at, until: drawn, answers: { "/api/monitors": { monitors } }, ...more });
/** Makes the copy, on its first page. Each on a screen of its own name. */
const made = (width, height) => async (p) => {
  await typed(p, width, height);
  await button(p, "Create copy at this size…").click();
  await p
    .getByRole("dialog")
    .getByLabel("Name", { exact: true })
    .fill(`Made ${width} ${height} ${Date.now() % 1000}`);
  await button(p, "Create copy").click();
  await p.getByRole("dialog").waitFor({ state: "hidden" });
  await settle(p);
};

export const states = [
  state("as-now", { files: { "screens/bar": bar }, act: settle }),
  state("nothing", { act: (p) => pick(p, VALUES, "No data") }),
  state("long", { act: (p) => pick(p, VALUES, "Very long names") }),
  state("top", { act: (p) => pick(p, VALUES, "Maximum values") }),
  state("wide", { act: (p) => pick(p, SIZE, /^16:9/) }),
  state("upright", { act: (p) => pick(p, SIZE, /^Portrait/) }),
  state("tablet", {
    async act(p) {
      await typed(p, 800, 480);
      await pick(p, VALUES, "Very long names");
    },
  }),
  state("sizes", {
    async open(p) {
      await p.keyboard.press("Escape");
      await button(p, SIZE).click();
      await p.getByRole("menuitemradio", { name: /^16:9/ }).waitFor();
      await p.waitForTimeout(300);
    },
  }),
  state("ask-wide", { act: asked(/^16:9/) }),
  state("ask-upright", { act: asked(/^Portrait/) }),
  state("ask-tablet", {
    async act(p) {
      await typed(p, 800, 480);
      await button(p, "Create copy at this size…").click();
      await p.waitForTimeout(3000);
    },
  }),
  state("ask-tiny", {
    async act(p) {
      await typed(p, 320, 240);
      await button(p, "Create copy at this size…").click();
      await p.waitForTimeout(3000);
    },
  }),
  state("ask-pinned", { at: "edit/pinned/main", files: { "screens/pinned": pinnedToo }, act: asked(/^Portrait/) }),
  state("ask-much", { at: "edit/many/page-0", files: { "screens/many": many }, act: asked(/^Portrait/) }),
  state("made-wide", { act: made(1920, 1080) }),
  state("made-upright", { act: made(1080, 1920) }),
  state("made-tablet", { act: made(800, 480) }),
  state("preview", { act: preview }),
  state("preview-long", {
    async act(p) {
      await pick(p, VALUES, "Very long names");
      await preview(p);
    },
  }),
  state("preview-upright", {
    async act(p) {
      await pick(p, SIZE, /^Portrait/);
      await preview(p);
    },
  }),
  state("preview-own", {
    async act(p) {
      await preview(p);
      await p.getByRole("radio", { name: "100 %" }).click();
    },
  }),
  state("preview-touched", {
    act: preview,
    open: async (p) => {
      await p.getByRole("dialog").locator('.card[data-card="load"]').click();
      await p.getByText(/^On a display: /).waitFor();
    },
  }),
];
