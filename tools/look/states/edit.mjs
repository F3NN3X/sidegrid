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

/** With free room, something pinned, a card that is too small, and two beside each other. */
const roomy = screen(
  "Kitchen display",
  [
    {
      id: "main",
      title: "Main",
      cards: [
        card("clock", "clock", [0, 0, 4, 6]),
        card("cpu", "cpu", [4, 0, 4, 6]),
        card("memory", "memory", [0, 6, 3, 6]),
      ],
    },
  ],
  { pinned: [{ id: "pin", widget: "sidegrid/uptime", at: [9, 0, 3, 3] }] },
);

/** One that is too small for what is on it. A screen of its own: it is really changed. */
const tiny = screen("Hall", [
  {
    ...main,
    cards: [
      card("clock", "clock", [0, 0, 4, 6]),
      card("tiny", "history", [6, 2, 1, 1]),
      card("other", "history", [9, 2, 1, 2]),
    ],
  },
]);

/** The page is there with its values: the clock goes. */
const drawn = (p) => p.getByText(/^\d\d:\d\d:\d\d$/);
const choose = (name) => (p) => p.getByRole("button", { name: new RegExp(`^${name}, `) }).click();
const cardOf = (id) => `button[data-card="${id}"]`;
/** Lets go of what the window before this one had, without doing anything. */
async function rest(p) {
  await p.keyboard.press("Escape");
  await p.mouse.up();
}
const middleOf = async (p, what, [u, v] = [0.5, 0.5]) => {
  const box = await p.locator(what).first().boundingBox();
  return [box.x + box.width * u, box.y + box.height * v];
};
async function take(p, from, to, at) {
  // It waits until it stands still, after the window got another size.
  await p.locator(from).first().hover();
  await p.mouse.down();
  await p.mouse.move(...(await middleOf(p, to, at)), { steps: 4 });
  await p.locator("[data-ghost]").waitFor();
}
/** Has something from one place to another, and holds it there. A place is what it is on, and where on that. */
const drag = (from, to, at) => async (p) => {
  await rest(p);
  await take(p, from, to, at);
};
/** Pulls an edge of the clock over so much of that card. */
const pull = (side, to, at) => async (p) => {
  await rest(p);
  await p.locator(cardOf("clock")).click();
  await take(p, `[data-edge="${side}"]`, to, at);
};
const openList = async (p) => {
  await rest(p);
  // The one of the window before this one closed with that.
  await button(p, "Add").click();
  await p.getByLabel("Search widgets").waitFor();
};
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
  {
    name: "move-free",
    at: "edit/roomy/main",
    files: { "screens/roomy": roomy },
    until: drawn,
    open: drag(cardOf("memory"), cardOf("cpu"), [0.6, 1.5]),
  },
  { name: "move-swap", at: "edit/roomy/main", until: drawn, open: drag(cardOf("clock"), cardOf("cpu")) },
  { name: "move-share", at: "edit/roomy/main", until: drawn, open: drag(cardOf("memory"), cardOf("cpu"), [0.9, 0.5]) },
  // On what is pinned.
  { name: "move-no", at: "edit/roomy/main", until: drawn, open: drag(cardOf("memory"), cardOf("cpu"), [1.6, 0.2]) },
  { name: "pull", at: "edit/roomy/main", until: drawn, open: pull("right", cardOf("cpu"), [0.25, 0.5]) },
  { name: "pull-stops", at: "edit/roomy/main", until: drawn, open: pull("right", cardOf("cpu"), [0.9, 0.5]) },
  {
    name: "keys",
    at: "edit/roomy/main",
    until: drawn,
    async open(p) {
      await rest(p);
      await p.locator(cardOf("clock")).click();
      await p.keyboard.press("ArrowRight");
      await p.locator("[data-ghost]").waitFor();
    },
  },
  {
    name: "too-small",
    at: "edit/tiny/main",
    files: { "screens/tiny": tiny },
    until: drawn,
    async open(p) {
      await rest(p);
      await p.locator(cardOf("tiny")).click();
      await p.keyboard.press("Shift+ArrowDown");
      await p.getByText(/is too small like this/).waitFor();
    },
  },
  { name: "add", at: "edit/roomy/main", until: drawn, open: openList },
  {
    name: "add-nothing",
    at: "edit/roomy/main",
    until: drawn,
    async open(p) {
      await openList(p);
      await p.getByLabel("Search widgets").fill("a widget that nobody made");
    },
  },
  {
    name: "add-no-room",
    at: "edit/usual/main",
    until: drawn,
    async open(p) {
      await openList(p);
      await p.getByLabel("Search widgets").fill("weather");
      await p.keyboard.press("Enter");
      await text("Put it on a new page")(p).waitFor();
    },
  },
  {
    name: "add-replace",
    at: "edit/roomy/main",
    until: drawn,
    async open(p) {
      await openList(p);
      await p.getByLabel("Search widgets").fill("weather");
      // The list lies over what is under it, and goes when something leaves it.
      const [x, y] = await middleOf(p, cardOf("cpu"));
      await p.locator("[popover] li > button").first().hover();
      await p.mouse.down();
      await p.mouse.move(x, y, { steps: 4 });
      await p.locator("[data-ghost]").waitFor();
    },
  },
  { name: "none", answers: { "/api/parts": none }, until: text("You have no screen yet") },
];
