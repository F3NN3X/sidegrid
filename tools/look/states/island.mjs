import { button, LONG, range } from "../made-up.mjs";

const card = (id, widget, at) => ({ id, widget: `sidegrid/${widget}`, at });
const screen = (title, island, more) => ({
  format: 1,
  title,
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 12, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [
    {
      id: "main",
      title: "Main",
      cards: [
        card("clock", "clock", [0, 0, 4, 12]),
        card("cpu", "cpu", [4, 0, 4, 12]),
        card("gpu", "gpu", [8, 0, 4, 12]),
      ],
    },
  ],
  island,
  ...more,
});
const music = {
  id: "ready-music",
  title: "Music",
  when: "media.playing",
  show: "{media.title}",
  icon: "music",
  open: {
    row: [
      { image: "media.cover", letters: "{media.title}", style: "cover", ratio: "1/1" },
      {
        col: [
          { text: "{media.title}", style: "title", lines: 2 },
          { text: "{media.artist}", style: "label", if: "media.artist" },
          { bar: "media.position", size: "S", if: "media.length" },
        ],
        gap: 4,
        grow: 1,
        justify: "center",
      },
    ],
    gap: 10,
    align: "center",
  },
};
const hot = {
  id: "hot",
  title: "Processor is busy",
  when: { value: "cpu.load", above: 5 },
  for: 10,
  show: "{cpu.load}",
  icon: "cpu",
};
const game = {
  id: "game",
  title: "A game began",
  when: { value: "game.running", changes: true },
  seconds: 5,
  show: "{game.name}",
  off: true,
};
const rules = [hot, music, game];
const values = [
  { value: "cpu.temp", label: "CPU" },
  { value: "gpu.temp", icon: "gpu", levels: { warning: 70, danger: 85 } },
  { value: "mem.load" },
];
const many = range(40).map((i) => ({
  ...hot,
  id: `r${i}`,
  title: i % 9 === 4 ? LONG.slice(0, 60) : `Rule ${i + 1}`,
  off: i % 5 === 2 || undefined,
}));
const now = Date.now();
const desk = (id, title, more) => ({ id, title, connections: 1, page: "main", holding: [], locked: false, ...more });
const shown = {
  on: true,
  hidden: false,
  shows: { from: "rule", id: "hot" },
  rules: [{ id: "hot", since: now - 60_000 }],
};
const said = (all, displays) => ({
  "/api/rules": {
    rules: [],
    island: all.map((rule) => ({ rule, holds: rule.id === "hot", lacks: [] })),
    displays,
  },
});
const display = (id, title, more) => ({
  ...{ id, title, paired: true, connections: 1, screen: "mine/look-island", page: "main", pages: [], locked: false },
  ...{ brightness: 100, island: true, ...more },
});
const one = { "/api/displays": { displays: [display("left", "Desk panel")] } };
const answers = { ...said(rules, [desk("left", "Desk panel", { island: shown })]), ...one };
const none = { answers: { ...one }, until: (p) => p.getByText("Ready to switch on") };
const alert = (id, title, more) => ({
  ...{ id, title, severity: "warning", when: { value: "gpu.temp", above: 85 }, text: "{alert.value}" },
  ...more,
});
const alerts = {
  "/api/files/alerts": {
    format: 1,
    alerts: [
      alert("hot", "Graphics card is hot"),
      alert("low", LONG.slice(0, 60), { severity: "danger", look: { style: "island" }, off: true }),
      alert("banner", "Not here", { look: { style: "banner" } }),
    ],
  },
};
const files = {
  "screens/look-island": screen("Desk", { rules }),
  "screens/look-island-none": screen("Kitchen"),
  "screens/look-island-many": screen(LONG.slice(0, 58), { rules: many }),
  "screens/look-island-values": screen("Values", { idle: ["time", "values"], values, every: 5 }),
  "screens/look-island-left": screen("Left", { edge: "left", shape: "notch", colors: "black", rules }),
  "screens/look-island-tall": screen("Tall", { edge: "bottom", rules }, { size: { width: 720, height: 1280 } }),
};

const at = (name, more) => ({
  name,
  at: "rules/island/look-island",
  answers,
  until: (p) => p.locator("[data-rule]"),
  ...more,
});
const of = (name, id, more) => at(name, { at: `rules/island/look-island-${id}`, ...more });
const open = (id) => (p) => p.locator(`[data-rule="${id}"] [data-part="open"]`).click();
const unfold = (title) => async (p) => {
  const fold = p.getByText(title, { exact: true });
  await fold.click();
  await fold.evaluate((node) => node.closest("details").scrollIntoView({ block: "center" }));
  await p.waitForTimeout(1500);
};
/** This part is right under the picture. */
const to = (title) => async (p) => {
  await p.getByRole("heading", { name: title, exact: true }).evaluate((node) => {
    node.closest("main").scrollBy(0, node.getBoundingClientRect().top - 440);
  });
  await p.waitForTimeout(1500);
};

export const states = [
  at("usual", { files }),
  of("none", "none", none),
  of("music", "none", {
    ...none,
    answers: { ...one, "/api/files/screens/look-island-none": screen("Kitchen") },
    act: (p) => p.getByRole("switch", { name: "Music", exact: true }).click(),
  }),
  of("many", "many", { answers: one }),
  at("alert", { act: (p) => p.getByRole("radio", { name: "An alert", exact: true }).click() }),
  at("alerts", { answers: { ...answers, ...alerts }, act: to("Alerts") }),
  at("two", {
    answers: {
      ...said(rules, [
        desk("left", "Desk panel", { island: shown }),
        desk("right", "Tablet", { island: { ...shown, hidden: true, shows: undefined } }),
      ]),
      "/api/displays": { displays: [display("left", "Desk panel"), display("right", "Tablet", { island: false })] },
    },
  }),
  at("display-off", {
    answers: {
      ...said(rules, [desk("left", "Desk panel", { island: { ...shown, on: false, shows: undefined } })]),
      ...one,
      "/api/files/displays": { format: 1, displays: [{ id: "left", title: "Desk panel", island: false }] },
    },
    until: (p) => p.getByRole("button", { name: "Settings of Desk panel" }),
  }),
  // Nothing plays music on the server that is looked at.
  of("lacks", "left", {
    answers: one,
    until: (p) => p.getByRole("button", { name: "Go to Data sources" }),
    act: to("What it shows by itself"),
  }),
  at("place", { act: unfold("More about its place") }),
  at("rule", { act: open("hot") }),
  at("rule-moment", { act: open("game") }),
  at("rule-touch", {
    async act(p) {
      await open("hot")(p);
      await unfold("What a touch does, and waiting")(p);
    },
  }),
  at("opened", {
    async act(p) {
      await open("ready-music")(p);
      await unfold("What it looks like when it is open")(p);
    },
  }),
  at("opened-none", {
    async act(p) {
      await open("hot")(p);
      await unfold("What it looks like when it is open")(p);
    },
  }),
  at("opened-add", {
    async act(p) {
      await open("ready-music")(p);
      await unfold("What it looks like when it is open")(p);
      await button(p, "Add a part").click();
    },
  }),
  at("look", { act: to("How it looks") }),
  at("look-each", { act: unfold("Each part of the look") }),
  of("values", "values", {
    answers: one,
    until: (p) => p.getByRole("group", { name: "What there is to read" }),
    act: to("When nothing happens"),
  }),
  of("clock", "values", {
    answers: one,
    until: (p) => p.getByText("Taking turns, and the clock"),
    act: unfold("Taking turns, and the clock"),
  }),
  of("left", "left"),
  of("tall", "tall"),
];
