import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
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

/** The same graph on cards of other shapes. */
const graphs = screen("Graphs", [
  {
    id: "main",
    title: "Main",
    cards: [
      card("clock", "clock", [0, 0, 2, 4]),
      card("low", "history", [2, 0, 6, 4]),
      card("least", "history", [8, 0, 3, 4]),
      card("usual", "history", [0, 4, 4, 8]),
      card("wide", "history", [4, 4, 8, 8]),
    ],
  },
  {
    id: "tall",
    title: "Tall",
    cards: [card("clock-tall", "clock", [0, 0, 3, 12]), card("tall", "history", [3, 0, 3, 12])],
  },
]);

/** With widgets that take values, and room beside them. */
const valued = screen("Values", [
  {
    id: "main",
    title: "Main",
    cards: [
      card("clock", "clock", [0, 0, 4, 6]),
      card("values", "values", [4, 0, 4, 6]),
      card("one", "value", [0, 6, 3, 6], { value: "gpu.temp" }),
    ],
  },
]);

/** Cards of several kinds, one locked and one hidden, and one whose package isn't installed. */
const several = screen("Living room", [
  {
    ...main,
    cards: [
      ...main.cards.slice(1, 5),
      { ...card("memory", "memory", [3, 8, 3, 4]), locked: true },
      { ...card("traffic", "traffic", [6, 8, 3, 4]), off: true },
      { ...card("nas", "", [9, 8, 3, 4], { drive: "all" }), widget: "example.storage/drives" },
      { ...card("drives", "drives", [9, 0, 3, 2]), title: LONG },
    ],
  },
  { id: "music", title: "Music", cards: [card("playing", "now-playing", [0, 0, 12, 6])] },
  { id: "full", title: "Full", cards: [card("all", "now-playing", [0, 0, 12, 12])] },
]);
/** Three of the same source, and two places it can be of. */
const weather = screen("Porch", [
  {
    id: "main",
    title: "Main",
    cards: [
      card("one", "forecast", [0, 0, 4, 12]),
      { ...card("two", "forecast", [4, 0, 4, 12]), connection: "place-1" },
      card("clock", "clock", [8, 0, 4, 12]),
    ],
  },
]);
const places = {
  "/api/connections": {
    connections: ["Oslo", LONG.slice(0, 40)].map((title, i) => ({
      ...{ id: `place-${i}`, title, for: "weather", state: "ok", fields: {}, secrets: [], version: "1" },
    })),
  },
};
/** On each edge, in place, over the page, on one page only and hidden. The island is where something is pinned. */
const layered = screen(
  "Study",
  [main, { ...usual.pages[1], pinned: false }, usual.pages[2]].map((page) => ({
    ...page,
    cards: page.cards.filter(({ id }) => id !== "traffic" && id !== "drives"),
  })),
  {
    island: { edge: "top" },
    pinned: [
      { id: "rail", name: "Pages", edge: "left", size: 72, rail: [{ pages: true }] },
      { id: "status", widget: "sidegrid/strip", edge: "bottom", size: 56 },
      { id: "playing-bar", widget: "sidegrid/on-air", edge: "bottom", size: 64 },
      {
        id: "over",
        widget: "sidegrid/value",
        edge: "top",
        mode: "float",
        size: 90,
        inset: 8,
        drawer: true,
        pages: ["main"],
      },
      { id: "fans", widget: "sidegrid/temps", at: [9, 8, 3, 4], pages: ["main", "game"] },
      { id: "only", widget: "sidegrid/cpu", at: [0, 0, 3, 4], mode: "float", pages: ["music"] },
      { id: "off", widget: "sidegrid/uptime", edge: "right", size: 280, off: true, title: LONG },
    ],
  },
);
/** Everything a rail can have, on one that stands and on one that lies. */
const railed = screen(
  "Hallway",
  [
    { ...main, badge: "clock.day" },
    { ...usual.pages[1], rail: false },
    {
      ...usual.pages[2],
      title: LONG.slice(0, 40),
      badge: { all: ["clock.day", { value: "agents.waiting", above: 0 }] },
    },
  ],
  {
    pinned: [
      {
        id: "rail",
        name: "Pages",
        edge: "left",
        size: 80,
        rail: [
          { pages: true, shape: "circle", plate: "card" },
          {
            id: "mic",
            title: "Microphone",
            icon: "mic",
            tint: true,
            tap: { do: "audio.mute", with: { channel: "{audio.channels.input-one.id}" } },
            hold: [{ page: "game" }],
            badge: "audio.channels.input-one.muted",
          },
          { space: true },
          { id: "small-clock", widget: "sidegrid/clock", settings: { face: "narrow" } },
        ],
      },
      {
        id: "low",
        name: "Keys",
        edge: "bottom",
        size: 64,
        rail: [
          { id: "lock", title: "Lock", icon: "lock", labels: true, tap: { do: "screen.lock" }, badge: "clock.day" },
          {
            id: "long",
            title: LONG.slice(0, 40),
            icon: { letters: "LG" },
            labels: true,
            plate: "contrast",
            tap: { page: "game" },
          },
          { space: true },
          { id: "load", widget: "sidegrid/value", settings: { value: "clock.day" } },
        ],
      },
    ],
  },
);
/** Pages under a page, and a second rail for them. */
const together = screen(
  "Rooms",
  [
    main,
    {
      ...usual.pages[1],
      id: "sound",
      title: "Sound",
      icon: "volume",
      cards: [{ id: "clock-sound", widget: "sidegrid/clock", at: [0, 0, 6, 12] }],
    },
    {
      id: "mixer",
      title: "Mixer",
      icon: "sliders",
      under: "sound",
      cards: [{ id: "clock-mixer", widget: "sidegrid/clock", at: [0, 0, 6, 12] }],
    },
    {
      id: "mics",
      title: LONG.slice(0, 40),
      icon: "mic",
      under: "sound",
      cards: [{ id: "clock-mics", widget: "sidegrid/clock", at: [0, 0, 6, 12] }],
    },
    { id: "games", title: "Games", icon: "game", cards: [] },
  ],
  {
    pinned: [
      { id: "rail", name: "Pages", edge: "left", size: 80, rail: [{ pages: true, labels: true }] },
      {
        id: "second",
        edge: "right",
        size: 110,
        rail: [
          { pages: true, which: "together", labels: true },
          { space: true },
          { id: "lock", title: "Lock", icon: "lock", half: true, tap: { do: "screen.lock" } },
          { id: "quiet", title: "Mute alerts", icon: "bell", half: true, tap: { do: "screen.mute" } },
        ],
        style: { icons: "L", current: "line", keyCorners: 20, corners: "pill" },
      },
      { id: "third", edge: "right", size: 60, name: "Beside it", rail: [{ pages: true, which: "together" }] },
    ],
  },
);
/** Pages that are in no group yet: one screen for each picture that makes one. */
const homelab = (title, pinned = []) =>
  screen(
    title,
    [
      main,
      ...["Homelab", "Servers", "Storage", "Network"].map((title, i) => ({
        id: title.toLowerCase(),
        title,
        icon: ["home", "server", "disk", "network"][i],
        cards: [{ id: `clock-${i}`, widget: "sidegrid/clock", at: [0, 0, 6, 12] }],
      })),
    ],
    { pinned: [{ id: "rail", edge: "left", size: 80, rail: [{ pages: true, labels: true }] }, ...pinned] },
  );

/** Batteries on rails without room to spare: an icon has to be large enough there, and nothing reaches the edge. */
const batteries = (id, view, percent) => ({
  id,
  widget: "sidegrid/batteries",
  settings: { view, percent, heading: false, name: false, note: false },
});
const full = screen(
  "Batteries",
  range(6).map((i) => ({ ...main, id: i ? `page-${i}` : "main", title: `Page ${i + 1}`, cards: i ? [] : main.cards })),
  {
    pinned: [
      { id: "wide", edge: "left", size: 107, rail: [{ pages: true }, batteries("list", "list", false)] },
      {
        id: "small",
        edge: "right",
        size: 80,
        rail: [batteries("pills", "pills", true), batteries("ring", "ring", false)],
      },
      {
        id: "low",
        edge: "bottom",
        size: 80,
        rail: [batteries("low-list", "list", true), batteries("low-ring", "ring", false)],
      },
    ],
  },
);
const layers = {
  "screens/full": full,
  "screens/rooms": together,
  "screens/rails": railed,
  "screens/layer": layered,
  "screens/layer-two": { ...usual, title: "Attic" },
};
/** The same widget on several pages. */
const alike = screen(
  "Values",
  range(3).map((i) => ({
    id: `page-${i}`,
    title: `Page ${i + 1}`,
    cards: range(3).map((j) => ({
      ...card(`value-${i}-${j}`, "value", [j * 4, 0, 4, 6], { value: "gpu.temp" }),
      title: i === 1 && j === 1 ? LONG : `Value ${i * 3 + j + 1}`,
    })),
  })),
);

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
  const one = p.locator(what).first();
  // It stands still a moment after the window got another size.
  await (await one.elementHandle()).waitForElementState("stable");
  const box = await one.boundingBox();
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
const picker = (p) => p.locator("[data-picker]");
/** What is seen of it is drawn: one picture after the other, and then their values. */
const tilesDrawn = async (p) => {
  // Those that were looked for are there.
  await p.waitForTimeout(300);
  await p.waitForFunction(() => {
    const { bottom } = document.querySelector("[data-picker]").getBoundingClientRect();
    const seen = [...document.querySelectorAll("[data-widget]")].filter(
      (one) => one.getBoundingClientRect().top < bottom,
    );
    return seen.every((one) => one.querySelector("[aria-hidden=true]")?.firstElementChild);
  });
  await p.waitForTimeout(700);
};
/** The picker with its widgets or its values. The one of the window before this one closed with Escape. */
const openPicker =
  (tab = "Widgets", asked = "") =>
  async (p) => {
    await rest(p);
    // It is beside the screen, or something was chosen before it.
    if (await picker(p).isVisible()) await button(picker(p), "Close (Esc)").click();
    await button(p, "Add").click();
    await picker(p)
      .getByRole("radio", { name: new RegExp(`^${tab}`) })
      .click();
    await p.getByLabel(new RegExp(`^Search (the )?${tab}`, "i")).fill(asked);
    if (tab === "Values") await p.waitForTimeout(1200);
    else await tilesDrawn(p);
  };
/** Takes the first value that is found to a place on the page, and holds it there. */
const dragValue = (asked, to, at) => async (p) => {
  await openPicker("Values", asked)(p);
  await take(p, '[role="option"]', to, at);
};
/** Chooses these, one after the other. */
const chooseAll =
  (...ids) =>
  async (p) => {
    await rest(p);
    await p.keyboard.press("Escape");
    for (const id of ids) await p.locator(cardOf(id)).click({ modifiers: ["Control"] });
  };
/** Chooses a rail, and opens one thing that is on it. */
const onRail = (id, name) => async (p) => {
  await chooseAll(id)(p);
  const details = p.getByRole("complementary", { name: "Details" });
  if (name) await details.locator("li button", { hasText: name }).first().click();
};
const three = chooseAll("system", "clock", "cpu");
const item = (p, name) => p.getByRole("menuitem", { name });
const menuOf = (id) => async (p) => {
  await rest(p);
  await p.locator(cardOf(id)).click({ button: "right" });
};
const pageTile = (id) => `[data-page-tile="${id}"] button[data-page]`;
const allPages = async (p) => {
  await button(p, "All pages").click();
  await p.locator("[data-all-pages]").waitFor();
};
/** Those that are seen are drawn, one after the other. */
const pagesDrawn = async (p) => {
  await p.mouse.up();
  // Open from the window before this one.
  if ((await p.locator("[data-all-pages]").count()) === 0) await allPages(p);
  await p.waitForFunction(() => {
    const { bottom } = document.querySelector("[data-all-pages]").getBoundingClientRect();
    const seen = [...document.querySelectorAll("[data-page-tile]")].filter(
      (one) => one.getBoundingClientRect().top < bottom - 20,
    );
    return seen.every((one) => one.querySelector("[aria-hidden=true]")?.firstElementChild);
  });
  await p.waitForTimeout(700);
};
const tab = (id) => `nav [data-page="${id}"]`;
/** Pulls a page in the row over the canvas onto another one, or to that place of it, and holds it there. */
const pullTab = (from, to, at) => async (p) => {
  await rest(p);
  await p.locator(tab(from)).hover();
  await p.mouse.down();
  // In a narrow window the row goes on under the pointer first, and what is aimed at comes into sight by that.
  for (let i = 0; i < 2; i++) await p.mouse.move(...(await middleOf(p, tab(to), at)), { steps: 4 });
  await p.locator("[data-pull-hint]").waitFor();
};
/** The second window finds it made: there the note isn't there any more. */
const madeGroup = (page, onto) => async (p) => {
  if ((await p.getByRole("group", { name: /^Group / }).count()) > 0) return;
  await pullTab(page, onto)(p);
  await p.mouse.up();
  await p.getByRole("region", { name: "Group buttons" }).waitFor();
};
const none = { widgets: [], themes: [], screens: [], commands: [], units: {}, scripts: false };

/** Two pages, and nothing on the first that leads to the other. */
const pages = [
  { id: "main", title: "Main", cards: [card("clock", "clock", [0, 0, 6, 12])] },
  { id: "two", title: "Page 2", cards: [] },
];
const stuck = screen("Two pages", pages, { pinned: [] });
let barsFile;
/** Displays from before there were dots on each new one, one for each of those screens. */
const bars = (folder) => {
  barsFile = join(folder, "state/displays.json");
  const one = (id, title) => ({ id, title, kind: "page", screen: `mine/${id}` });
  const displays = [one("stuck", "Example bar"), one("unstuck", "Example tablet")];
  writeFileSync(barsFile, JSON.stringify({ format: 1, displays }));
};
const barsNow = () => JSON.parse(readFileSync(barsFile, "utf8")).displays;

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
    until: text("This page is empty. Add a widget."),
  },
  {
    name: "gone",
    at: "edit/usual/main",
    until: drawn,
    async act(p) {
      await p.route("**/api/**", (route) => route.abort());
      await text("Server disconnected")(p).waitFor();
    },
    open: (p) => text("Server disconnected")(p).click(),
  },
  {
    name: "refused",
    at: "edit/refused/main",
    files: { "screens/refused": refused },
    until: drawn,
    // The studio itself leaves no tap behind that leads to a page that is gone, so the save is refused for it here.
    async act(p) {
      const error = { code: "findings", say: "Check for errors in your changes.", findings: [] };
      await p.route("**/api/files/screens/refused", (route) =>
        route.request().method() === "PUT" ? route.fulfill({ status: 422, json: { error } }) : route.fallback(),
      );
      await button(p.getByRole("navigation", { name: "Screen pages" }), "Game").click({ button: "right" });
      await p.getByRole("menuitem", { name: "Remove" }).click();
    },
    open: (p) => text("Not on the displays yet")(p).first().click(),
  },
  { name: "no-way", at: "edit/stuck/main", files: { "screens/stuck": stuck }, before: bars, until: drawn },
  {
    // On a display of its own: it is really pressed.
    name: "no-way-on",
    at: "edit/unstuck/main",
    files: { "screens/unstuck": stuck },
    until: drawn,
    async act(p) {
      const press = button(p, "Turn on page dots and swiping");
      const isOn = () => barsNow().find(({ id }) => id === "unstuck").dots === true;
      // The second window finds it on.
      if (!isOn()) await press.click();
      await press.waitFor({ state: "detached" });
      for (let i = 0; i < 40 && !isOn(); i++) await p.waitForTimeout(100);
      if (!isOn()) throw new Error("the display has no dots in its file");
    },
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
  { name: "add", at: "edit/roomy/main", until: drawn, open: openPicker() },
  { name: "add-found", at: "edit/roomy/main", until: drawn, open: openPicker("Widgets", "temperature") },
  { name: "add-elsewhere", at: "edit/roomy/main", until: drawn, open: openPicker("Values", "time rings") },
  { name: "add-nothing", at: "edit/roomy/main", until: drawn, open: openPicker("Widgets", "that nobody made") },
  {
    name: "add-no-room",
    at: "edit/usual/main",
    until: drawn,
    async open(p) {
      await openPicker("Widgets", "weather")(p);
      await p.keyboard.press("Enter");
      await text("Add to new page")(p).waitFor();
    },
  },
  {
    name: "add-replace",
    at: "edit/roomy/main",
    until: drawn,
    async open(p) {
      await openPicker("Widgets", "weather")(p);
      await take(p, "[data-widget]", cardOf("cpu"));
    },
  },
  {
    name: "add-beside",
    at: "edit/roomy/main",
    until: drawn,
    async act(p) {
      await openPicker()(p);
      await button(p, "Dock beside screen").click();
    },
    open: tilesDrawn,
  },
  {
    // Chosen with the mouse and removed with a key: nothing round the canvas says that it has the focus.
    name: "removed",
    at: "edit/removed/main",
    files: { "screens/removed": usual },
    until: drawn,
    async act(p) {
      await p.locator("button[data-card]").nth(3).click();
      await p.keyboard.press("Delete");
      await p.getByText(/^.* removed\. Ctrl/).waitFor();
    },
  },
  {
    // The view is the user's own, and the card that comes is still seen.
    name: "add-zoomed",
    at: "edit/zoomed/main",
    files: { "screens/zoomed": roomy },
    until: drawn,
    async act(p) {
      for (let i = 0; i < 3; i++) await button(p, "Zoom in (+)").click();
      await openPicker("Widgets", "time rings")(p);
      await p.keyboard.press("Enter");
      await picker(p).waitFor({ state: "detached" });
    },
  },
  { name: "graphs", at: "edit/graphs/main", files: { "screens/graphs": graphs }, until: drawn },
  { name: "graphs-tall", at: "edit/graphs/tall", until: drawn },
  { name: "values", at: "edit/roomy/main", until: drawn, open: openPicker("Values") },
  { name: "values-away", at: "edit/roomy/main", until: drawn, open: openPicker("Values", "steam") },
  { name: "values-long", at: "edit/roomy/main", until: drawn, open: openPicker("Values", "the long one") },
  { name: "values-nothing", at: "edit/roomy/main", until: drawn, open: openPicker("Values", "that nobody has") },
  {
    name: "value-free",
    at: "edit/values/main",
    files: { "screens/values": valued },
    until: drawn,
    open: dragValue("processor load", cardOf("clock"), [2.6, 0.5]),
  },
  { name: "value-into", at: "edit/values/main", until: drawn, open: dragValue("processor load", cardOf("values")) },
  { name: "value-instead", at: "edit/values/main", until: drawn, open: dragValue("processor load", cardOf("one")) },
  { name: "value-has", at: "edit/values/main", until: drawn, open: dragValue("memory load", cardOf("values")) },
  {
    name: "value-chosen",
    at: "edit/values/main",
    until: drawn,
    async open(p) {
      await openPicker("Values")(p);
      await p.keyboard.press("Escape");
      await choose("Values")(p);
      await button(p, "Add").click();
      await p.getByRole("radio", { name: "Into Values" }).waitFor();
    },
  },
  {
    // A screen of its own: it is really changed.
    name: "value-dropped",
    at: "edit/dropped/main",
    files: { "screens/dropped": valued },
    until: drawn,
    async act(p) {
      // The second window finds it there.
      if ((await p.locator(cardOf("value")).count()) > 0) return p.locator(cardOf("value")).click();
      await dragValue("processor load", cardOf("clock"), [2.6, 0.5])(p);
      await p.mouse.up();
      await p.getByRole("radio", { name: "Gauge", exact: true }).click();
      await p.waitForTimeout(1500);
    },
  },
  {
    name: "several",
    at: "edit/several/main",
    files: { "screens/several": several },
    until: drawn,
    open: three,
  },
  {
    name: "several-connection",
    at: "edit/porch/main",
    files: { "screens/porch": weather },
    answers: places,
    until: drawn,
    open: chooseAll("one", "two"),
  },
  { name: "page-connection", at: "edit/porch/main", answers: places, until: drawn, open: rest },
  {
    name: "several-look",
    at: "edit/several-look/main",
    files: {
      "screens/several-look": screen("Hall", [
        {
          ...main,
          cards: main.cards.map((one, i) => ({ ...one, opacity: 60 + i * 5, colors: { accent: "#ff8800" } })),
        },
      ]),
    },
    until: drawn,
    async open(p) {
      await three(p);
      const fold = p.getByRole("complementary").locator("details").first();
      if (!(await fold.evaluate((one) => one.open))) await fold.locator("summary").click();
    },
  },
  {
    name: "several-frame",
    at: "edit/roomy/main",
    until: drawn,
    async open(p) {
      await rest(p);
      await p.mouse.move(...(await middleOf(p, cardOf("memory"), [1.9, 0.7])));
      await p.mouse.down();
      await p.mouse.move(...(await middleOf(p, cardOf("clock"), [0.8, 0.8])), { steps: 4 });
      await p.locator("[data-marquee]").waitFor();
    },
  },
  {
    name: "several-swap",
    at: "edit/several/main",
    until: drawn,
    async open(p) {
      await chooseAll("clock", "history")(p);
      await p.locator(cardOf("clock")).hover();
      await p.mouse.down();
      await p.mouse.move(...(await middleOf(p, cardOf("system"), [0.3, 0.5])), { steps: 4 });
      await p.locator("[data-ghost]").first().waitFor();
    },
  },
  {
    name: "several-no",
    at: "edit/several/main",
    until: drawn,
    async open(p) {
      await chooseAll("clock", "history")(p);
      await p.locator(cardOf("clock")).hover();
      await p.mouse.down();
      await p.mouse.move(...(await middleOf(p, cardOf("system"), [0.5, 1.5])), { steps: 4 });
      await p.locator("[data-ghost]").first().waitFor();
    },
  },
  { name: "menu-card", at: "edit/several/main", until: drawn, open: menuOf("clock") },
  {
    name: "menu-several-to",
    at: "edit/several/main",
    until: drawn,
    async open(p) {
      await three(p);
      await button(p.getByRole("complementary"), "Move to page…").click();
      await item(p, "Music").waitFor();
    },
  },
  {
    name: "menu-ground",
    at: "edit/roomy/main",
    until: drawn,
    async open(p) {
      await rest(p);
      await p.mouse.click(...(await middleOf(p, cardOf("cpu"), [0.5, 1.5])), { button: "right" });
    },
  },
  {
    name: "menu-page",
    at: "edit/several/main",
    until: drawn,
    async open(p) {
      await rest(p);
      await button(p.getByRole("navigation", { name: "Screen pages" }), "Music").click({ button: "right" });
    },
  },
  {
    name: "list",
    at: "edit/several/main",
    until: drawn,
    async open(p) {
      await rest(p);
      const list = p.getByRole("region", { name: "On the page" });
      if (!(await list.isVisible())) await button(p, "Page contents").click();
      await list
        .getByRole("button", { name: /^Network, hidden|, hidden$/ })
        .first()
        .click();
    },
  },
  { name: "locked", at: "edit/several/main", until: drawn, open: chooseAll("memory") },
  { name: "no-package", at: "edit/several/main", until: drawn, open: chooseAll("nas") },
  {
    name: "like",
    at: "edit/alike/page-0",
    files: { "screens/alike": alike },
    until: (p) => p.locator(cardOf("value-0-0")),
    async open(p) {
      await p.keyboard.press("Escape");
      await menuOf("value-0-0")(p);
      await item(p, /^Copy settings/).click();
    },
  },
  { name: "all-pages", at: "edit/much/page-3", until: drawn, open: pagesDrawn },
  {
    name: "all-pages-drag",
    at: "edit/several/main",
    until: drawn,
    async open(p) {
      await pagesDrawn(p);
      await p.locator(pageTile("full")).hover();
      await p.mouse.down();
      await p.mouse.move(...(await middleOf(p, pageTile("music"), [0.2, 0.5])), { steps: 4 });
    },
  },
  { name: "layer", at: "edit/layer/main/pinned", files: layers, until: drawn },
  { name: "layer-page", at: "edit/layer/main", until: drawn },
  { name: "layer-edge", at: "edit/layer/main/pinned", until: drawn, open: chooseAll("playing-bar") },
  { name: "layer-place", at: "edit/layer/main/pinned", until: drawn, open: chooseAll("fans") },
  { name: "layer-rail", at: "edit/layer/main/pinned", until: drawn, open: chooseAll("rail") },
  { name: "layer-rail-list", at: "edit/rails/main/pinned", until: drawn, open: chooseAll("rail") },
  { name: "layer-rail-pages", at: "edit/rails/main/pinned", until: drawn, open: onRail("rail", "Pages") },
  { name: "layer-rail-page", at: "edit/rails/main/pinned", until: drawn, open: onRail("rail", "Main") },
  { name: "rail-batteries", at: "edit/full/main", until: drawn },
  {
    name: "rail-pointed",
    at: "edit/rails/main",
    until: drawn,
    async open(p) {
      await p.mouse.move(...(await middleOf(p, '[data-pinned-card="rail"]', [0.5, 0.33])));
      await p.waitForTimeout(700);
    },
  },
  {
    name: "rail-pressed",
    at: "edit/rails/main",
    until: drawn,
    act: async (p) => p.mouse.click(...(await middleOf(p, '[data-pinned-card="rail"]', [0.5, 0.33]))),
  },
  { name: "rooms", at: "edit/rooms/mixer", until: drawn },
  { name: "rooms-over", at: "edit/rooms/sound", until: drawn },
  { name: "rooms-all", at: "edit/rooms/mixer", until: drawn, open: pagesDrawn },
  {
    name: "group-onto",
    at: "edit/homelab/homelab",
    files: {
      "screens/homelab": homelab("Homelab"),
      "screens/homelab-came": homelab("Homelab two"),
      "screens/homelab-taken": homelab("Homelab three", [
        { id: "agents", widget: "sidegrid/agents", edge: "right", size: 260 },
      ]),
    },
    until: drawn,
    open: pullTab("servers", "homelab"),
  },
  { name: "group-between", at: "edit/homelab/homelab", until: drawn, open: pullTab("network", "servers", [0.05, 0.5]) },
  { name: "group-into", at: "edit/rooms/main", until: drawn, open: pullTab("games", "mixer", [0.8, 0.5]) },
  { name: "group-out", at: "edit/rooms/mixer", until: drawn, open: pullTab("mixer", "main", [0.1, 0.5]) },
  { name: "group-came", at: "edit/homelab-came/homelab", until: drawn, act: madeGroup("servers", "homelab") },
  {
    name: "group-all-came",
    at: "edit/homelab-all/homelab",
    files: { "screens/homelab-all": homelab("Homelab four") },
    until: drawn,
    async act(p) {
      await pagesDrawn(p);
      if ((await p.locator("[data-grouped]").count()) > 0) return;
      await p.locator(pageTile("servers")).hover();
      await p.mouse.down();
      await p.mouse.move(...(await middleOf(p, pageTile("homelab"))), { steps: 4 });
      await p.mouse.up();
      await p.getByRole("region", { name: "Group buttons" }).waitFor();
    },
  },
  { name: "group-taken", at: "edit/homelab-taken/homelab", until: drawn, act: madeGroup("servers", "homelab") },
  {
    name: "group-choose",
    at: "edit/homelab/homelab",
    until: drawn,
    act: async (p) => {
      await p.locator(tab("homelab")).click({ button: "right" });
      await item(p, "Add to group…").click();
      for (const name of ["Servers", "Storage"]) await p.getByRole("checkbox", { name }).check();
    },
  },
  {
    name: "group-choose-more",
    at: "edit/rooms/main",
    until: drawn,
    act: async (p) => {
      await p.locator(tab("games")).click({ button: "right" });
      await item(p, "Add to group…").click();
    },
  },
  {
    name: "group-menu",
    at: "edit/rooms/mixer",
    until: drawn,
    open: async (p) => {
      await rest(p);
      await p.locator(tab("mixer")).click({ button: "right" });
    },
  },
  {
    name: "group-all-into",
    at: "edit/rooms/mixer",
    until: drawn,
    async open(p) {
      // Else it would be let go there.
      if (await p.locator("[data-pull-hint]").isVisible()) await p.keyboard.press("Escape");
      await pagesDrawn(p);
      await p.locator(pageTile("games")).hover();
      await p.mouse.down();
      await p.mouse.move(...(await middleOf(p, pageTile("sound"))), { steps: 4 });
    },
  },
  { name: "rooms-list", at: "edit/rooms/mixer/pinned", until: drawn, open: chooseAll("rail") },
  { name: "rooms-look", at: "edit/rooms/mixer/pinned", until: drawn, open: chooseAll("second") },
  {
    name: "rooms-look-below",
    at: "edit/rooms/mixer/pinned",
    until: drawn,
    open: async (p) => {
      await chooseAll("second")(p);
      await p.getByLabel("Button corners", { exact: true }).scrollIntoViewIfNeeded();
      await p.getByRole("radiogroup", { name: "Presets" }).scrollIntoViewIfNeeded();
      await p.waitForTimeout(800);
    },
  },
  { name: "rooms-pages", at: "edit/rooms/mixer/pinned", until: drawn, open: onRail("second", "Pages in group") },
  { name: "rooms-half", at: "edit/rooms/mixer/pinned", until: drawn, open: onRail("second", "Lock") },
  {
    name: "rooms-none",
    at: "edit/rooms/main/pinned",
    until: drawn,
    open: async (p) => {
      await p.keyboard.press("Escape");
      await p.getByRole("complementary", { name: "Details" }).getByRole("button", { name: "Second rail" }).click();
    },
  },
  {
    name: "rooms-add",
    at: "edit/rooms/main/pinned",
    until: drawn,
    open: async (p) => {
      await rest(p);
      if (!(await picker(p).isVisible())) await button(p, "Add").click();
      await p.locator("[data-picker]").getByRole("button", { name: "Second rail" }).click();
    },
  },
  { name: "layer-rail-key", at: "edit/rails/main/pinned", until: drawn, open: onRail("rail", "Microphone") },
  { name: "layer-rail-low", at: "edit/rails/main/pinned", until: drawn, open: onRail("low", LONG.slice(0, 40)) },
  { name: "layer-rail-widget", at: "edit/rails/main/pinned", until: drawn, open: onRail("rail", "Clock") },
  {
    name: "layer-rail-add",
    at: "edit/rails/main/pinned",
    until: drawn,
    async open(p) {
      await onRail("rail")(p);
      await button(p, "Add to the rail").click();
      await item(p, "Lock the page").waitFor();
    },
  },
  {
    name: "layer-rail-choose",
    at: "edit/rails/main/pinned",
    until: drawn,
    async open(p) {
      if (await p.getByRole("dialog").isVisible()) return;
      await onRail("rail")(p);
      await button(p, "Add to the rail").click();
      await item(p, "A widget…").click();
      await p.getByRole("dialog").getByText("Processor").first().waitFor();
      await p.waitForTimeout(1500);
    },
  },
  { name: "layer-several", at: "edit/layer/main/pinned", until: drawn, open: chooseAll("rail", "fans") },
  {
    name: "layer-order",
    at: "edit/layer/main/pinned",
    until: drawn,
    open: drag(cardOf("playing-bar"), cardOf("status"), [0.5, 0.9]),
  },
  {
    name: "layer-to-side",
    at: "edit/layer/main/pinned",
    until: drawn,
    async open(p) {
      await rest(p);
      await p.locator(cardOf("playing-bar")).hover();
      await p.mouse.down();
      await p.mouse.move(...(await middleOf(p, "[data-over]", [0.97, 0.5])), { steps: 4 });
      await p.locator("[data-ghost]").waitFor();
    },
  },
  {
    name: "layer-no",
    at: "edit/layer/main/pinned",
    until: drawn,
    open: drag(cardOf("fans"), cardOf("fans"), [-2.5, 0.5]),
  },
  { name: "layer-menu", at: "edit/layer/main/pinned", until: drawn, open: menuOf("fans") },
  {
    name: "layer-pin",
    at: "edit/layer/main",
    until: drawn,
    async open(p) {
      await menuOf("clock")(p);
      await item(p, "Pin to every page…").click();
      await item(p, "Bottom").waitFor();
    },
  },
  {
    name: "layer-add",
    at: "edit/layer/main/pinned",
    until: drawn,
    async open(p) {
      await rest(p);
      if (await picker(p).isVisible()) await button(picker(p), "Close (Esc)").click();
      await button(p, "Add").click();
      await p.waitForTimeout(2500);
    },
  },
  {
    name: "layer-add-edge",
    at: "edit/layer/main/pinned",
    until: drawn,
    async open(p) {
      await openPicker("Widgets", "weather")(p);
      await p.locator("[data-widget]").first().hover();
      await p.mouse.down();
      await p.mouse.move(...(await middleOf(p, "[data-over]", [0.97, 0.5])), { steps: 4 });
      await p.locator("[data-ghost]").waitFor();
    },
  },
  {
    name: "layer-list",
    at: "edit/layer/main/pinned",
    until: drawn,
    async open(p) {
      await rest(p);
      const list = p.getByRole("region", { name: "Pinned" });
      if (!(await list.isVisible())) await button(p, "Pinned items").click();
      await list.waitFor();
    },
  },
  {
    name: "layer-share",
    at: "edit/layer/main/pinned",
    until: drawn,
    async open(p) {
      await rest(p);
      await p.keyboard.press("Escape");
      if (await p.getByRole("dialog").isVisible()) return;
      await button(p, /^Use on every screen/).click();
    },
  },
  { name: "layer-all", at: "edit/layer/main/pinned", until: drawn, open: pagesDrawn },
  {
    name: "layer-empty",
    at: "edit/nothing/main/pinned",
    until: text("No pinned items yet. Select Add."),
  },
  { name: "none", answers: { "/api/parts": none }, until: text("No screens yet") },
];
