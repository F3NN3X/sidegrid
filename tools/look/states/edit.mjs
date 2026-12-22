import { button, LONG, range, text } from "../made-up.mjs";

const card = (id, widget, at, settings) => ({ id, widget: `sidegrid/${widget}`, at, ...(settings && { settings }) });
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
const main = {
  id: "main",
  title: "Main",
  icon: "home",
  cards: [
    card("glance", "glance", [0, 0, 12, 2]),
    card("system", "system", [0, 2, 5, 6]),
    card("clock", "clock", [5, 2, 4, 6]),
    card("history", "history", [9, 2, 3, 6]),
    card("cpu", "cpu", [0, 8, 3, 4]),
    card("memory", "memory", [3, 8, 3, 4]),
    card("traffic", "traffic", [6, 8, 3, 4]),
    card("drives", "drives", [9, 8, 3, 4]),
  ],
};
const usual = screen("Desk", [
  main,
  { id: "game", title: "Game", icon: "game", cards: [card("fps", "fps", [0, 0, 6, 12])] },
  { id: "music", title: "Music", icon: "music", cards: [card("playing", "now-playing", [0, 0, 12, 12])] },
]);
const many = range(40).map((i) => ({
  ...main,
  id: `page-${i}`,
  title: i === 3 ? LONG.slice(0, 40) : `Page ${i + 1}`,
  cards: main.cards.map((one) => ({ ...one, id: `${one.id}-${i}` })),
}));
/** It opens a page that is taken away, so the checker refuses it. */
const opens = { ...card("open", "page-keys", [0, 2, 3, 6]), tap: { page: "game" } };
const refused = screen("Kitchen", [
  { ...main, cards: [...main.cards.slice(2), opens] },
  { id: "game", title: "Game", cards: [] },
]);

/** The page is there with its values: the clock goes. */
const drawn = (p) => p.getByText(/^\d\d:\d\d:\d\d$/);
const choose = (name) => (p) => p.getByRole("button", { name: new RegExp(`^${name}, `) }).click();
const none = { widgets: [], themes: [], screens: [], commands: [], units: {}, scripts: false };

export const states = [
  { name: "usual", at: "edit/usual/main", files: { "screens/usual": usual }, until: drawn },
  { name: "chosen", at: "edit/usual/main", until: drawn, act: choose("Clock") },
  {
    name: "much",
    at: "edit/much/page-3",
    files: { "screens/much": screen(`${LONG}.`.slice(0, 60), many) },
    until: drawn,
  },
  {
    name: "empty-screen",
    at: "edit/nothing/main",
    files: { "screens/nothing": screen("New screen", [{ id: "main", title: "Main", cards: [] }], { pinned: [] }) },
    until: text("Nothing is on this page yet."),
  },
  {
    name: "gone",
    at: "edit/usual/main",
    until: drawn,
    async act(p) {
      await p.route("**/api/**", (route) => route.abort());
      await text("The server is gone")(p).waitFor();
    },
    open: (p) => text("The server is gone")(p).click(),
  },
  {
    name: "refused",
    at: "edit/refused/main",
    files: { "screens/refused": refused },
    until: drawn,
    async act(p) {
      await button(p.getByRole("navigation", { name: "Pages of the screen" }), "Game").click({ button: "right" });
      await p.getByRole("menuitem", { name: "Remove" }).click();
    },
    open: (p) => text("Not on the displays yet")(p).click(),
  },
  {
    name: "ways",
    at: "edit/usual/main",
    until: drawn,
    open: (p) => p.getByRole("button", { name: /^Desk/ }).click(),
  },
  { name: "none", answers: { "/api/parts": none }, until: text("You have no screen yet") },
];
