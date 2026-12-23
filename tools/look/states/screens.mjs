import { button, LONG, range, text } from "../made-up.mjs";

const card = (id, widget, at) => ({ id, widget: `sidegrid/${widget}`, at });
const page = (id, title, cards) => ({ id, title, cards });
const screen = (title, width, height, pages, more) => ({
  format: 1,
  title,
  size: { width, height },
  grid: { columns: 12, rows: 12, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages,
  rules: [{ id: "game", when: "game.running", page: pages[0].id }],
  pinned: [{ id: "rail", edge: "left", size: 72, rail: [{ pages: true }] }],
  island: { edge: "top" },
  ...more,
});
const main = page("main", "Main", [
  card("system", "system", [0, 0, 6, 12]),
  card("clock", "clock", [6, 0, 6, 6]),
  card("cpu", "cpu", [6, 6, 3, 6]),
  card("memory", "memory", [9, 6, 3, 6]),
]);
const music = page("music", "Music", [card("playing", "now-playing", [0, 0, 12, 12])]);
const own = {
  desk: screen("Desk", 1920, 550, [main, music, page("late", LONG.slice(0, 40), [])]),
  hall: screen("Hall", 1080, 1920, [music], { fit: "keep" }),
  wall: screen(LONG, 1920, 1080, [main]),
};
const forty = Object.fromEntries(
  range(40).map((i) => {
    const one = Object.values(own)[i % 3];
    return [`screen-${i}`, { ...one, title: i % 7 === 3 ? `${LONG.slice(0, 55)} ${i}` : `Screen ${i + 1}` }];
  }),
);
/** These are the user's, whatever other states have made. */
const parts = (screens) => (all) => ({
  ...all,
  screens: [
    ...all.screens.filter(({ name }) => !name.startsWith("mine/")),
    ...Object.entries(screens).map(([id, doc]) => ({ name: `mine/${id}`, version: "1", doc, files: [] })),
  ],
});

const display = (id, title, shows, connections = 1, more = {}) => {
  const { pages } = own[shows] ?? forty[shows];
  return {
    ...{ id, title, connections, paired: true, screen: `mine/${shows}`, page: pages[0].id },
    ...{ pages: pages.map((one) => ({ id: one.id, title: one.title })), locked: false, brightness: 80, island: true },
    ...more,
  };
};
const three = [
  display("desk", "Desk panel", "desk"),
  display("kitchen", "Kitchen tablet", "hall", 0),
  display("hall", LONG, "wall", 0, { paired: false }),
];
const many = range(40).map((i) => display(`d${i}`, i % 5 ? `Display ${i + 1}` : `${LONG} ${i}`, `screen-${i}`, i % 3));
const settingsOf = {
  desk: { brightness: 80, dots: true, cursor: false, fps: 30, touch: { hold: 800, show: ["dots"] } },
  kitchen: { page: "music", idle: { minutes: 15, brightness: 10 }, effects: "calm" },
};
const documentOf = (list) => ({
  format: 1,
  displays: list.map(({ id, title, screen }) => ({ id, title, kind: "page", screen, ...settingsOf[id] })),
});
const answers = (displays, screens, more) => ({
  "/api/displays": { displays },
  "/api/files/displays": documentOf(displays),
  "/api/parts": parts(screens),
  // Never those of whoever runs this.
  "/api/monitors": {
    monitors: [
      { title: "Example 27", width: 2560, height: 1440 },
      { title: "", width: 1920, height: 550 },
    ],
  },
  ...Object.fromEntries(Object.entries(screens).map(([id, doc]) => [`/api/files/screens/${id}`, doc])),
  ...more,
});
const usual = answers(three, own, {
  "/api/remotes": { remotes: [{ id: "phone", title: "Phone", since: "2026-01-31T18:30:00Z" }] },
});
/** Their port was left, and one was sent away. */
const left = answers(
  three.map((one, i) => ({ ...one, connections: 0, paired: false, left: i === 2 ? undefined : 4000 })),
  own,
);
const none = answers([], {});
const one = answers(three.slice(0, 1), { ...forty, desk: own.desk });
const opens = (screen, to) => ({ ...screen, pinned: [{ ...screen.pinned[0], tap: { screen: `mine/${to}` } }] });
/** Others name the first one. */
const named = answers(
  three,
  { ...own, hall: opens(own.hall, "desk"), wall: opens(own.wall, "desk") },
  {
    "/api/files/alerts": {
      format: 1,
      alerts: ["Too hot", "Disk full"].map((title, i) => ({ id: `a${i}`, title, screens: ["mine/desk"] })),
    },
  },
);
/** Deletes them one after the other. */
const deletes = (titles) => async (p) => {
  for (const title of titles) {
    await p.getByRole("button", { name: `More for ${title}`, exact: true }).click();
    await p.getByRole("menuitem", { name: "Delete" }).click();
    await button(p, `Take it back: ${title}`).waitFor();
  }
};
const until = (p) => p.locator("article .stage").first();
/** Every picture that can be seen is drawn. */
const open = (p) =>
  p.waitForFunction(() =>
    [...document.querySelectorAll("[style*='--k']")].every((box) => {
      const { top, bottom, width } = box.getBoundingClientRect();
      return width === 0 || bottom < 0 || top > innerHeight || box.querySelector(".host");
    }),
  );
/** The note about them is above everything else. */
const openNote = async (p) => {
  await p.getByRole("button", { name: "Take it back" }).first().scrollIntoViewIfNeeded();
  await open(p);
};
const usually = { answers: usual, until, open };
/** Two that are called Desk: a template, and a package's. */
const desks = (all) => {
  const { screens, ...others } = parts({ "desk-template": { ...own.desk, template: true } })(all);
  return { ...others, screens: [...screens, { name: "acme.desks/desk", version: "1", doc: own.desk, files: [] }] };
};

export const states = [
  { name: "none", answers: none, until: text("No display yet") },
  { name: "one", answers: answers([three[0]], { desk: own.desk }), until, open },
  { name: "usual", ...usually },
  { name: "display", at: "screens/display/desk", ...usually },
  { name: "away", at: "screens/display/kitchen", ...usually },
  {
    name: "display-more",
    at: "screens/display/desk",
    ...usually,
    act: async (p) => {
      for (const title of ["More", "How fingers are read"]) await p.locator("summary", { hasText: title }).click();
      await p.getByText("Show what a touch did").scrollIntoViewIfNeeded();
    },
  },
  { name: "left", answers: left, until: (p) => p.getByText("to be let in again: open"), open },
  { name: "nobody", at: "screens/display/nobody", ...usually },
  { name: "screen", at: "screens/screen/desk", ...usually },
  { name: "much", answers: answers(many, forty), until, open },
  { name: "forty", answers: one, until, open },
  { name: "list", answers: one, until, open, act: (p) => p.getByRole("radio", { name: "List" }).click() },
  {
    name: "carried",
    ...usually,
    act: async (p) => {
      await open(p);
      await p.getByRole("button", { name: "Hall, settings", exact: true }).hover();
      await p.mouse.down();
      await p.getByRole("button", { name: "Desk panel, settings" }).hover({ force: true });
    },
  },
  {
    name: "new",
    ...usually,
    act: async (p) => {
      await button(p, "New screen").click();
      await text("Example 27")(p).waitFor();
      await p.getByRole("radio", { name: "Quiet clock" }).focus();
    },
    // Those that the edge of the dialog hides are never drawn.
    open: (p) => p.locator("label", { hasText: "Quiet clock" }).locator(".host").waitFor(),
  },
  {
    ...{ name: "new-mixed", ...usually, answers: { ...usual, "/api/parts": desks } },
    act: async (p) => {
      await button(p, "New screen").click();
      await text("Example 27")(p).waitFor();
    },
    open: async (p) => {
      const last = p.locator("label", { hasText: "Desk" }).last();
      await last.scrollIntoViewIfNeeded();
      await last.locator(".host").waitFor();
    },
  },
  {
    name: "deleted",
    answers: one,
    until,
    open: openNote,
    act: deletes([forty["screen-3"].title, "Screen 2", "Screen 3"]),
  },
  { name: "deleted-many", answers: one, until, open: openNote, act: deletes(range(6).map((i) => `Screen ${i + 12}`)) },
  { name: "delete", at: "screens/screen/desk", answers: named, until, open, act: (p) => button(p, "Delete").click() },
  { name: "status", answers: usual, until, open: (p) => button(p, "Live on 1 display").click() },
  {
    name: "wrong-code",
    answers: none,
    until: text("No display yet"),
    act: async (p) => {
      await button(p, "Add a display").click();
      await p.getByLabel("Code").fill("bcdfgh");
      await button(p, "Let in").click();
      await p.getByRole("alert").waitFor();
    },
  },
  {
    name: "gone",
    answers: { "/api/displays": "gone" },
    until: text("Waiting for Sidegrid. The studio opens in its app."),
  },
];
