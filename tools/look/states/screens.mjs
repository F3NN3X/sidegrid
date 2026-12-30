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
  desk: {
    brightness: 80,
    dots: true,
    cursor: false,
    fps: 30,
    touch: { hold: 800, show: ["dots"] },
    gestures: {
      two: { up: { page: "music" } },
      three: { tap: { do: "screen.mute" }, down: { do: "deck.press", with: { deck: "sidegrid-1", key: "1" } } },
    },
  },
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
  "/api/monitors/kept": { kept: [] },
  ...Object.fromEntries(Object.entries(screens).map(([id, doc]) => [`/api/files/screens/${id}`, doc])),
  ...more,
});
const usual = answers(three, own, {
  "/api/remotes": {
    remotes: [
      { id: "phone", title: "Phone", since: "2026-01-31T18:30:00Z", connected: true, reads: true, edits: false },
      { id: "desk", title: LONG, since: "2026-02-28T07:05:00Z", connected: false, reads: false, edits: false },
      {
        id: "deck",
        title: "Deck",
        since: "2026-02-28T07:05:00Z",
        connected: false,
        reads: false,
        edits: false,
        left: 3932,
      },
    ],
  },
});
/** Other PCs were let in to edit, and may or may not now. */
const editors = (edit) => {
  const since = "2026-02-28T07:05:00Z";
  const one = (id, title, more) => ({ id, title, since, connected: false, reads: false, edits: true, ...more });
  const remotes = [
    one("laptop", "Laptop", { connected: edit }),
    one("long", LONG),
    one("old", "Old PC", { left: 3932 }),
  ];
  return {
    ...usual,
    "/api/files/settings": { format: 1, network: { others: true, edit } },
    "/api/network": { port: 3932, others: true, pc: "LIVING-ROOM", usual: 3932 },
    "/api/remotes": { remotes },
  };
};
const seeEditors = (p) => p.getByRole("button", { name: "Revoke access" }).last().scrollIntoViewIfNeeded();
const monitors = [
  { title: "Example 32", path: "a", main: true, shared: false, width: 3840, height: 2160 },
  { title: "Example 27", path: "b", main: false, shared: false, width: 2560, height: 1440 },
  { title: "", path: "c", main: false, shared: false, width: 1920, height: 550 },
];
const lots = range(40).map((i) => ({
  ...monitors[i % 3],
  title: i % 2 ? LONG : "Example 27",
  path: `${i}`,
  main: i === 0,
}));
/** The second and the third show the same, and Windows doesn't say what the first one is. */
const useless = monitors.map((one, i) => ({ ...one, path: i ? one.path : "", shared: i > 0 }));
/** The first one is a window on the second monitor. */
const onMonitor = {
  ...usual,
  "/api/monitors": { monitors },
  "/api/files/displays": (() => {
    const doc = documentOf(three);
    const [first, ...others] = doc.displays;
    return { ...doc, displays: [{ ...first, kind: "window", monitor: "Example 27", path: "b" }, ...others] };
  })(),
};
/** That monitor is gone, and there is a new one. */
const isInstead = {
  ...onMonitor,
  "/api/monitors": { monitors: [monitors[0], { ...monitors[1], title: "Example 34", path: "d", height: 720 }] },
  "/api/files/displays": (() => {
    const doc = onMonitor["/api/files/displays"];
    const [first, ...others] = doc.displays;
    return { ...doc, displays: [{ ...first, screen: "mine/desk", panel: { port: "a", turn: 0 } }, ...others] };
  })(),
};
/** It asks only after a minute, which goes by faster here. */
const seesInstead = async (p) => {
  await p.evaluate(() => {
    const [now, since] = [Date.now, Date.now()];
    Date.now = () => since + (now() - since) * 4;
  });
  await p.getByRole("button", { name: /^(Use it for|Use this monitor)/ }).waitFor({ timeout: 40_000 });
};
/** Another display has the monitor of the first one, and stands before it. */
const twoOnOne = (() => {
  const doc = onMonitor["/api/files/displays"];
  const [first, second, ...others] = doc.displays;
  return { ...doc, displays: [{ ...second, kind: "window", monitor: "Example 27", path: "b" }, first, ...others] };
})();
/** Rust Panel shows the second one on the monitor of the first one. */
const isTwice = (title, panel) => {
  const all = three.map((one, i) => (i < 2 ? { ...one, connections: 1, ...(i === 0 && title && { title }) } : one));
  const doc = onMonitor["/api/files/displays"];
  const [first, ...others] = doc.displays;
  return {
    ...onMonitor,
    "/api/displays": { displays: all },
    "/api/files/displays": {
      ...doc,
      displays: [{ ...first, title: all[0].title, monitor: title ?? first.monitor, panel }, ...others],
    },
    "/api/shown-twice": { twice: [{ window: "desk", page: "kitchen" }] },
  };
};
const seesTwice = (p) => p.getByText("shows Sidegrid twice").waitFor();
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
    await p.getByRole("button", { name: `More options for ${title}`, exact: true }).click();
    await p.getByRole("menuitem", { name: "Delete" }).click();
    await button(p, `Undo delete · ${title}`).waitFor();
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
  await p.getByRole("button", { name: "Undo" }).first().scrollIntoViewIfNeeded();
  await open(p);
};
const usually = { answers: usual, until, open };
/** Arrangements of the monitors: the one of now, one that can be put back, and one with a monitor that is away. */
const at = (title, x, y, width, height) => ({ title, x, y, width, height });
const wide = [at("Example 32", 0, 0, 3840, 2160), at("Example 27", 3840, 360, 2560, 1440)];
const arrangements = [
  { id: "m1", title: "Work", now: true, missing: [], monitors: wide },
  { id: "m2", title: "Films", now: false, missing: [], monitors: [at("Example TV", 0, 0, 3840, 2160)] },
  {
    ...{ id: "m3", title: LONG.slice(0, 60), now: false, missing: ["Example 27"] },
    monitors: [...wide, at("", -1080, -200, 1080, 1920), at("Example 9", 0, 2160, 1920, 480)],
  },
];
const arranged = (kept, isOn) => ({
  ...usual,
  "/api/monitors/kept": { kept },
  "/api/files/settings": { format: 1, safety: { desktop: isOn } },
});
const seeArranged = (p) =>
  p.getByRole("heading", { name: "Monitors of this PC" }).evaluate((own) => own.scrollIntoView());
/** Two that are called Desk: a template, and a package's. */
const desks = (all) => {
  const { screens, ...others } = parts({ "desk-template": { ...own.desk, template: true } })(all);
  return { ...others, screens: [...screens, { name: "acme.desks/desk", version: "1", doc: own.desk, files: [] }] };
};

export const states = [
  { name: "none", answers: none, until: text("No display yet") },
  { name: "one", answers: answers([three[0]], { desk: own.desk }), until, open },
  { name: "usual", ...usually },
  {
    name: "remotes",
    ...usually,
    open: (p) => p.getByRole("button", { name: "Unpair" }).last().scrollIntoViewIfNeeded(),
  },
  { name: "editors", answers: editors(true), until, open: seeEditors },
  { name: "editors-off", answers: editors(false), until, open: seeEditors },
  {
    name: "let-in-pc",
    answers: editors(true),
    until,
    act: async (p) => {
      await button(p, "Add a display").click();
      await p.getByRole("menuitem", { name: "A browser or another device" }).click();
      await p.getByLabel("Device type").selectOption("editor");
    },
  },
  { name: "arranged", answers: arranged(arrangements, true), until, open: seeArranged },
  { name: "arranged-off", answers: arranged(arrangements.slice(0, 1), false), until, open: seeArranged },
  {
    name: "arranged-new",
    answers: arranged([], true),
    until,
    act: (p) => button(p, "Remember this arrangement").click(),
    open: seeArranged,
  },
  { name: "display", at: "screens/display/desk", ...usually },
  { name: "away", at: "screens/display/kitchen", ...usually },
  {
    name: "display-light",
    at: "screens/display/desk",
    ...usually,
    act: (p) => p.getByText("Keep device awake").scrollIntoViewIfNeeded(),
  },
  {
    name: "display-more",
    at: "screens/display/desk",
    ...usually,
    act: async (p) => {
      for (const title of ["More", "Touch detection"]) await p.locator("summary", { hasText: title }).click();
      await p.getByText("Show touch action").scrollIntoViewIfNeeded();
    },
  },
  {
    name: "display-gestures",
    at: "screens/display/desk",
    ...usually,
    act: async (p) => {
      for (const title of ["More", "Multi-finger gestures"]) await p.locator("summary", { hasText: title }).click();
      await p.getByText("Two-finger swipe up", { exact: true }).scrollIntoViewIfNeeded();
    },
  },
  {
    name: "display-gestures-end",
    at: "screens/display/desk",
    ...usually,
    act: async (p) => {
      for (const title of ["More", "Multi-finger gestures"]) await p.locator("summary", { hasText: title }).click();
      await p.getByText("Enable Press Stream Deck keys").scrollIntoViewIfNeeded();
    },
  },
  { name: "left", answers: left, until: (p) => p.getByText("to be paired again: open"), open },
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
    name: "add",
    answers: usual,
    until,
    open: (p) => button(p, "Add a display").click(),
  },
  ...["none", "one", "used", "main", "forty", "shared", "nameless"].map((which) => ({
    name: `monitor-${which}`,
    isInApp: true,
    answers: {
      ...onMonitor,
      "/api/monitors": { monitors: { none: [], forty: lots, shared: useless, nameless: useless }[which] ?? monitors },
    },
    until,
    act: async (p) => {
      await button(p, "Add a display").click();
      await p.getByRole("menuitem", { name: "Monitor on this PC" }).click();
      const at = { one: 2, used: 1, main: 0, forty: 2, shared: 2, nameless: 0 }[which];
      if (at !== undefined) await p.getByRole("dialog").getByRole("radio").nth(at).check();
    },
  })),
  { name: "window", at: "screens/display/desk", answers: onMonitor, until, open },
  {
    name: "window-away",
    at: "screens/display/desk",
    answers: { ...onMonitor, "/api/monitors": { monitors: [] } },
    until,
    open,
  },
  { name: "instead", at: "screens", answers: isInstead, until, open, act: seesInstead },
  { name: "instead-details", at: "screens/display/desk", answers: isInstead, until, open, act: seesInstead },
  ...["size", "touch"].map((step) => ({
    ...{ name: `instead-${step}`, at: "screens", answers: isInstead, until, open },
    act: async (p) => {
      await seesInstead(p);
      await p.getByRole("button", { name: /^(Use it for|Use this monitor)/ }).click();
      if (step === "touch") await p.getByRole("dialog").getByRole("button", { name: "Not now" }).click();
      await p
        .getByRole("dialog")
        .getByText(step === "size" ? "is made for" : "Touch was set up")
        .waitFor();
    },
  })),
  { name: "twice", at: "screens", answers: isTwice(), until, open, act: seesTwice },
  { name: "twice-new", at: "screens/display/desk/new", answers: isTwice(), until, open, act: seesTwice },
  { name: "twice-long", at: "screens", answers: isTwice(LONG), until, open, act: seesTwice },
  {
    name: "twice-close",
    at: "screens",
    answers: isTwice(undefined, { port: "a", turn: 0 }),
    until,
    open,
    act: (p) => p.getByRole("button", { name: /^Close the window of/ }).click(),
  },
  {
    name: "window-shared",
    at: "screens/display/desk",
    answers: { ...onMonitor, "/api/monitors": { monitors: useless } },
    until,
    open,
  },
  {
    name: "window-second",
    at: "screens/display/desk",
    answers: { ...onMonitor, "/api/files/displays": twoOnOne },
    until,
    open,
  },
  {
    name: "window-send-away",
    at: "screens/display/desk",
    answers: onMonitor,
    until,
    open,
    act: (p) => button(p, "Close window").click(),
  },
  {
    name: "window-brought",
    at: "screens/display/desk",
    answers: {
      ...answers([{ ...three[0], connections: 0, paired: false }, ...three.slice(1)], own),
      "/api/monitors": { monitors: [] },
      "/api/files/displays": onMonitor["/api/files/displays"],
    },
    until,
    open,
  },
  {
    name: "address",
    at: "screens/display/desk",
    answers: { ...usual, "/api/displays/desk/address": { key: "0123456789abcdef".repeat(4) } },
    until,
    act: async (p) => {
      await button(p, "In Rust Panel").click();
      await button(p, "Generate address").click();
      await p.getByLabel("Address").waitFor();
    },
  },
  {
    name: "address-ends",
    at: "screens/display/desk",
    answers: usual,
    until,
    act: (p) => button(p, "In Rust Panel").click(),
  },
  {
    name: "wrong-code",
    answers: none,
    until: text("No display yet"),
    act: async (p) => {
      await button(p, "Add a display").click();
      await p.getByRole("menuitem", { name: "A browser or another device" }).click();
      await p.getByLabel("Code").fill("bcdfgh");
      await button(p, "Pair").click();
      await p.getByRole("alert").waitFor();
    },
  },
  {
    name: "let-in-remote",
    answers: none,
    until: text("No display yet"),
    act: async (p) => {
      await button(p, "Connect a Stream Deck or another remote").click();
      await p.getByLabel("Allow reading values").check();
      await p.getByLabel("Allow reading values").scrollIntoViewIfNeeded();
    },
  },
  {
    name: "gone",
    answers: { "/api/displays": "gone" },
    until: text("Waiting for Sidegrid. Studio opens in the desktop app."),
  },
];
