import { button, LONG, range } from "../made-up.mjs";

const card = (id, widget, at) => ({ id, widget: `sidegrid/${widget}`, at });
const page = (id, title, cards) => ({ id, title, cards });
const pages = [
  page("main", "Main", [card("system", "system", [0, 0, 6, 12]), card("clock", "clock", [6, 0, 6, 12])]),
  page("gaming", "Gaming", [card("cpu", "cpu", [0, 0, 6, 12]), card("gpu", "gpu", [6, 0, 6, 12])]),
  page("music", "Music", [card("playing", "now-playing", [0, 0, 12, 12])]),
];
const screen = (title, rules, more) => ({
  format: 1,
  title,
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 12, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages,
  rules,
  ...more,
});
const load = { value: "cpu.load", above: 5 };
const deep = {
  any: [
    "game.running",
    { all: [load, { any: ["obs.streaming", { all: ["media.playing", { value: "game.name", has: "x" }] }] }] },
  ],
};
const several = { all: [load, "!obs.streaming", { any: [{ value: "media.title", is: "" }, "game.running"] }] };
const usual = [
  { id: "game", when: "game.running", page: "gaming" },
  { id: "hot", when: { value: "cpu.temp", above: 5 }, page: "gaming", for: 10 },
  { id: "music", when: "media.playing", page: "music" },
  { id: "busy", when: load, page: "main" },
  { id: "words", when: { value: "obs.state", is: ["live", "recording"] }, page: "main", off: true },
];
const odd = [
  { id: "gone", when: "game.running", page: "party" },
  { id: "value", when: { value: "libre.no-such.thing", above: 80 }, page: "music" },
  { id: "deep", when: deep, page: "main" },
  { id: "several", when: several, page: "gaming" },
  { id: "bytes", when: { value: "mem.used", above: 8_000_000_000 }, page: "music", for: 0 },
];
const forty = range(40).map((i) => page(`p${i}`, i % 9 === 4 ? LONG.slice(0, 40) : `Page ${i + 1}`, []));
const many = range(60).map((i) => ({
  id: `r${i}`,
  when: i % 7 === 3 ? { value: "game.name", has: LONG } : { value: "cpu.temp", above: 20 + i },
  page: `p${i % 40}`,
}));
const files = {
  "screens/rules": screen("Desk", usual),
  "screens/rules-none": screen("Kitchen", []),
  "screens/rules-many": screen(LONG.slice(0, 58), many, { pages: forty }),
};

const now = Date.now();
const display = (id, title, more) => ({
  ...{ id, title, connections: 1, page: "gaming", rule: "hot", holding: [], locked: false },
  ...{ fixed: false, off: false, starts: false, alert: false },
  ...more,
});
/** What the server says of these rules, with these true. */
const said = (rules, holds, displays, more = {}) => ({
  rules: rules.map((rule) => ({ rule, holds: holds.includes(rule.id), lacks: [], ...more[rule.id] })),
  displays: displays.map((one) => ({ ...one, holding: holds.map((id) => ({ id, at: now - 60_000 })) })),
});
const soon = (all) => ({
  ...all,
  displays: all.displays.map((one) => ({ ...one, holding: one.holding.map(({ id }) => ({ id, at: now + 9e6 })) })),
});
const HOLDS = ["hot", "busy"];
const answers = (...displays) => ({ "/api/rules": said(usual, HOLDS, displays) });
const left = display("left", "Desk panel");
const oddAnswers = {
  "/api/files/screens/rules": screen("Desk", odd),
  "/api/rules": said(odd, ["several"], [display("left", "Desk panel", { rule: "several" })], {
    value: { lacks: ["libre.no-such.thing"] },
  }),
};
const right = display("right", LONG, { page: "music", rule: undefined, waits: now + 200_000 });

/** What runs, and what was in front before the studio. */
const running = {
  "programs.front": "Video Editor",
  programs: ["Mail", "Video Editor", "Browser", "Music", "Chat", "Files (2)"].map((name) => ({
    name,
    memory: 1e8,
    count: 1,
  })),
};
const inFront = {
  "/api/files/screens/rules": screen("Desk", [
    { id: "front", when: { value: "programs.front", is: "Video Editor" }, page: "gaming" },
  ]),
  "/api/rules": said([{ id: "front" }], ["front"], [left]),
  "/api/live": {
    events: [
      ["open", { connection: "made-up", version: 1, every: 10_000 }],
      ["values", { at: 0, full: true, set: running }],
    ]
      .map(([event, data]) => `event: ${event}\ndata: ${JSON.stringify(data)}\n\n`)
      .join(""),
  },
};
const hidden = (all) => ({
  ...all,
  sources: all.sources.map((one) => (["steam", "twitch"].includes(one.id) ? { ...one, hidden: true } : one)),
});

const did = (action, more) => ({ do: action, ...more });
const scenes = [
  {
    ...{ id: "stream", title: "Start streaming", icon: "video" },
    steps: [
      did({ do: "obs.mic", with: { on: false } }),
      did({ do: "obs.scene", with: { scene: "Live" } }, { wait: 2, else: "go-on" }),
      did({ do: "obs.stream", with: { on: true } }),
      did({ screen: "mine/rules" }),
      did({ page: "gaming" }),
    ],
  },
  { id: "night", title: "Good night", steps: [did({ do: "media.play", with: { on: false } })] },
  { id: "long", title: LONG.slice(0, 60), steps: [did({ page: "party" })] },
  { id: "new-scene", title: "New scene", steps: [] },
  {
    ...{ id: "evening", title: "Evening" },
    steps: [did({ do: "wallpaper.set", with: { picture: "mine/harbour.jpg" } }), did({ do: "programs.start" })],
  },
  {
    ...{ id: "work", title: "Work" },
    steps: [did({ do: "monitors.arrange", with: { arrangement: "m1" } })],
  },
  {
    ...{ id: "quiet", title: "Quiet while live", when: { all: ["obs.streaming", load] }, for: 10, back: true },
    steps: [
      did({ do: "audio.mute", with: { channel: "input:0" } }),
      did({ do: "audio.level", with: { channel: "output:0", value: 20 } }),
    ],
  },
];
const stands = {
  stream: { state: "running", text: "Step 2 of 5" },
  long: { back: true, state: "failed", text: "Step 1 of 1: Page not found on this display's screen." },
  night: { back: true, state: "partly", text: "Done, but 1 of 2 failed. Step 1 of 2: Media isn't playing." },
};
const rows = scenes.map(({ id, title, icon = null }) => ({
  ...{ id, name: title, icon, state: "ready", text: null },
  ...stands[id],
}));
const live = [
  ["open", { connection: "made-up", version: 1, every: 10_000 }],
  ["values", { at: 0, full: true, set: { "scenes.list": rows } }],
];
const ofScenes = {
  "/api/monitors/kept": { kept: [{ id: "m1", title: "Work", now: false, missing: [], monitors: [] }] },
  ...answers(left),
  "/api/files/scenes": { format: 1, scenes },
  "/api/displays": {
    displays: [left, right].map(({ id, title }) => ({
      ...{ id, title, paired: true, connections: 1, page: "gaming", pages: [{ id: "gaming", title: "Gaming" }] },
      ...{ locked: false, brightness: 80, island: true },
    })),
  },
  "/api/live": {
    events: live.map(([event, data]) => `event: ${event}\ndata: ${JSON.stringify(data)}\n\n`).join(""),
  },
};

const at = (name, more) => ({
  name,
  at: "rules/pages/rules",
  answers: answers(left),
  until: (p) => p.getByText("Shown now"),
  ...more,
});
const open = (place) => (p) => p.locator('[data-part="open"]').nth(place).click();
const seen = { until: (p) => p.locator("[data-rule]"), act: (p) => p.waitForTimeout(700) };

export const states = [
  // Those of one state are there for all of them.
  at("usual", { files }),
  at("open", { act: open(1) }),
  at("no-display", { answers: answers(), until: (p) => p.getByText("True now, but no display").first() }),
  at("two", { answers: answers(left, right) }),
  at("on-which", {
    answers: answers(left, right),
    open: (p) => button(p, "Try Gaming on a display").first().click(),
  }),
  at("tried", {
    answers: answers(display("left", "Desk panel", { page: "music", tried: { page: "music", until: now + 9e6 } })),
    until: (p) => p.getByText("because you try it out"),
  }),
  at("touched", {
    // What they have to hold for isn't over either: the touch is said first.
    answers: {
      "/api/rules": soon(said(usual, HOLDS, [display("left", "Desk panel", { rule: undefined, waits: now + 9e6 })])),
    },
    until: (p) => p.getByText("the display was touched").first(),
  }),
  at("front", { ...seen, answers: inFront, act: open(0), open: (p) => button(p, "Running now").click() }),
  at("typed", {
    ...{ ...seen, answers: inFront, act: open(0), isInApp: true },
    open: async (p) => {
      await p.getByLabel("Text").first().fill("video editor");
      await p.keyboard.press("Tab");
    },
  }),
  at("hidden", {
    answers: { ...answers(left), "/api/values": hidden },
    act: open(1),
    open: (p) => p.locator('[data-rule] [aria-haspopup="listbox"]').first().click(),
  }),
  at("page", { at: "rules/pages/rules/gaming" }),
  at("none", { at: "rules/pages/rules-none", answers: {}, until: (p) => button(p, "New rule") }),
  at("new", {
    at: "rules/pages/rules-none",
    answers: {},
    until: (p) => button(p, "New rule"),
    async act(p) {
      await button(p, "New rule").click();
      await button(p, "Choose a value").click();
      await p.getByRole("combobox", { name: "Search values" }).fill("processor load");
      await p.keyboard.press("Enter");
      await p.getByRole("radio", { name: "Gaming" }).click();
    },
  }),
  at("new-degrees", {
    at: "rules/pages/rules-none",
    answers: {},
    until: (p) => button(p, "New rule"),
    async act(p) {
      await button(p, "New rule").click();
      await button(p, "Choose a value").click();
      await p.getByRole("combobox", { name: "Search values" }).fill("processor temperature");
      await p.getByRole("option").first().click();
    },
  }),
  at("odd", {
    ...seen,
    answers: oddAnswers,
  }),
  at("deep", {
    until: (p) => p.locator("[data-rule]"),
    act: open(2),
    answers: oddAnswers,
  }),
  at("several", {
    until: (p) => p.locator("[data-rule]"),
    act: open(3),
    answers: oddAnswers,
  }),
  at("many", { at: "rules/pages/rules-many", answers: {}, ...seen }),
  at("gone", { answers: { "/api/rules": "gone" }, ...seen }),
  at("scenes", { at: "rules/scenes", answers: ofScenes, until: (p) => p.getByText("Step 2 of 5") }),
  at("scenes-none", {
    at: "rules/scenes",
    answers: { "/api/files/scenes": { format: 1, scenes: [] } },
    until: (p) => button(p, "New scene"),
  }),
  at("scene", {
    at: "rules/scenes/stream",
    answers: ofScenes,
    until: (p) => p.getByText("Step 2 of 5"),
    act: (p) => p.getByText("Waits 2 s first").click(),
  }),
  at("scene-ask", {
    at: "rules/scenes/night",
    answers: ofScenes,
    until: (p) => button(p, "Try it"),
    act: (p) => button(p, "Try it").click(),
  }),
  at("scene-wallpaper", {
    at: "rules/scenes/evening",
    answers: ofScenes,
    until: (p) => button(p, "Try it"),
    act: (p) => p.getByText("Set the wallpaper").first().click(),
  }),
  at("scene-itself", {
    at: "rules/scenes/quiet",
    answers: ofScenes,
    until: (p) => button(p, "Try it"),
    act: (p) => p.getByText("Mute").first().click(),
  }),
  at("scene-itself-add", {
    at: "rules/scenes/quiet",
    answers: ofScenes,
    until: (p) => button(p, "Try it"),
    act: (p) => button(p, "Next action").click(),
  }),
  at("scene-monitors", {
    at: "rules/scenes/work",
    answers: ofScenes,
    until: (p) => button(p, "Try it"),
    act: (p) => p.getByText("Arrange the monitors").first().click(),
  }),
  at("scene-new", {
    at: "rules/scenes/new-scene",
    answers: ofScenes,
    until: (p) => button(p, "Choose action"),
    act: (p) => button(p, "Choose action").click(),
  }),
  at("edit", {
    at: "edit/rules/gaming",
    async act(p) {
      await p.locator('[data-part="open"]').first().click();
      await p.getByText("Automatic display").scrollIntoViewIfNeeded();
    },
  }),
];
