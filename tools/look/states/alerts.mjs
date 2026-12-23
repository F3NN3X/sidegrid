import { button, LONG, range } from "../made-up.mjs";

const card = (id, widget, at) => ({ id, widget: `sidegrid/${widget}`, at });
const screen = (title, more) => ({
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
    { id: "gaming", title: "Gaming", cards: [card("fps", "fps", [0, 0, 12, 12])] },
  ],
  ...more,
});
const hot = {
  id: "hot",
  title: "Graphics card is hot",
  severity: "warning",
  when: { value: "gpu.temp", above: 85 },
  for: 10,
  until: { value: "gpu.temp", below: 80 },
  text: "{alert.value}",
};
const mail = {
  id: "mail",
  title: "Mail",
  severity: "info",
  notice: { apps: ["Mail"], has: "invoice" },
  text: "{notice.app}: {notice.title} {notice.text}",
};
const usual = [
  hot,
  { ...hot, id: "memory", title: "Memory is almost full", severity: "danger", when: { value: "mem.load", above: 90 } },
  { id: "game", title: "A game started", severity: "info", when: { value: "game.running", changes: true } },
  mail,
  {
    ...hot,
    id: "all",
    title: "All of it",
    again: 600,
    look: { style: "banner", at: "b", behind: "dim", size: "L", seconds: 0 },
    highlight: ["gpu", "gone"],
    go: { page: "gaming", back: true },
    screens: ["mine/alerts-desk"],
  },
  { ...hot, id: "off", title: "Not now", off: true },
];
const many = range(40).map((i) => ({
  ...hot,
  id: `a${i}`,
  title: i % 9 === 4 ? LONG.slice(0, 60) : `Alert ${i + 1}`,
  off: i % 5 === 2 || undefined,
}));
const odd = [
  { ...hot, id: "newer", title: "Of another version", when: { value: "gpu.temp", nearly: 80 } },
  { ...hot, id: "gone", title: "Of a value that is gone", when: { value: "libre.no-such.thing", above: 5 } },
  { ...hot, id: "agents", title: "No history", when: { value: "agents.waiting", above: 0 }, until: undefined },
];
const doc = (alerts, more) => ({ format: 1, alerts, ...more });

const now = Date.now();
const stands = {
  hot: { holds: true, on: true, since: now - 600_000 },
  memory: { holds: true, waits: now + 9e6 },
  game: { last: now - 7_200_000 },
  mail: { quiet: "muted" },
  all: { lacks: ["gpu.temp"] },
  newer: { never: "unread" },
  gone: { lacks: ["libre.no-such.thing"] },
};
const said = (alerts, more) => ({
  open: [],
  history: [],
  alerts: alerts.map(({ id }) => ({ id, holds: false, on: false, seen: false, lacks: [], ...stands[id] })),
  ...more,
});
const wrong = (id, title, severity, words) => ({
  ...{ id: `${id}-1`, alert: id, title, severity, since: now - 600_000, test: false },
  text: { template: words, values: [{ name: "gpu.temp", value: 88, unit: "°C" }] },
});
const open = [
  wrong("hot", "Graphics card is hot", "warning", "{gpu.temp}"),
  { ...wrong("memory", "Memory is almost full", "danger", LONG), test: true },
];
const answers = (alerts, more, file) => ({
  "/api/files/alerts": doc(alerts, file),
  "/api/alerts": said(alerts, more),
});
const display = (id, title, more) => ({
  ...{ id, title, paired: true, connections: 1, screen: "mine/alerts-desk", page: "main", pages: [], locked: false },
  ...{ brightness: 100, island: true, ...more },
});
const displays = {
  "/api/displays": { displays: [display("left", "Desk panel"), display("tablet", "Tablet", { connections: 0 })] },
};
/** Five minutes in which it was too hot twice. */
const heat = {
  "/api/history": {
    name: "gpu.temp",
    from: now - 300_000,
    to: now,
    step: 5000,
    points: range(60).map((i) => {
      const mean = Math.round(74 + 14 * Math.sin(i / 7) + (i % 3));
      return [now - 300_000 + i * 5000, mean, mean, mean];
    }),
  },
  "/api/alerts/past": { holds: false, lacks: [], from: now - 300_000, to: now, times: [now - 240_000, now - 30_000] },
};
const allowed = { "/api/files/settings": { format: 1, notices: { apps: ["Mail", LONG] } } };

const at = (name, more) => ({
  name,
  at: "rules/alerts",
  answers: { ...answers(usual, { open }), ...displays, ...heat },
  until: (p) => p.locator("[data-alert]"),
  ...more,
});
const one = (name, id, more) =>
  at(name, { at: `rules/alerts/${id}`, until: (p) => p.getByText("How it looks", { exact: true }), ...more });
/** It is where it can be seen, and what is in it was drawn. */
const unfold = (title) => async (p) => {
  await p.getByText(title, { exact: true }).click();
  await p.getByText(title, { exact: true }).scrollIntoViewIfNeeded();
  await p.locator("details[open]").evaluate((node) => node.scrollIntoView());
  await p.waitForTimeout(2500);
};
const begin = (p) => button(p, "New alert").click();
const none = { answers: { ...answers([]), ...displays, ...heat }, until: (p) => button(p, "New alert") };

export const states = [
  at("usual", { files: { "screens/alerts-desk": screen("Desk", { island: {} }) } }),
  at("none", none),
  at("many", { answers: { ...answers(many), ...displays } }),
  at("muted", {
    answers: { ...answers(usual, { muted: now + 1_800_000 }, { quiet: { from: "22:00", to: "07:00" } }) },
  }),
  at("broken", {
    answers: { "/api/files/alerts": { refuses: { code: "broken", say: "The file of the alerts can't be read." } } },
    until: (p) => p.getByText("can't be opened"),
  }),
  at("new", { ...none, act: begin }),
  at("new-value", {
    ...none,
    async act(p) {
      await begin(p);
      await button(p, "Choose a value").click();
      await p.getByRole("combobox", { name: "Search the values" }).fill("graphics card temp");
      await p.keyboard.press("Enter");
      await button(p, "Until it is under another number").click();
    },
  }),
  at("new-notice", {
    ...none,
    async act(p) {
      await begin(p);
      await p.getByRole("button", { name: /^A notification of Windows/ }).click();
    },
  }),
  one("one", "hot", { act: (p) => p.getByText("2 times").waitFor() }),
  one("one-fahrenheit", "hot", {
    answers: {
      ...answers(usual),
      ...displays,
      ...heat,
      "/api/parts": (parts) => ({ ...parts, units: { ...parts.units, temperature: "F" } }),
    },
    act: (p) => p.getByText("2 times").waitFor(),
  }),
  one("one-look", "hot", { act: unfold("How it looks") }),
  one("one-more", "all", { act: unfold("More") }),
  one("one-notice", "mail", { answers: { ...answers(usual), ...displays, ...allowed } }),
  one("one-notice-every", "mail", {
    answers: { ...answers(usual), ...displays, "/api/files/settings": { format: 1, notices: { every: true } } },
  }),
  one("odd", "newer", { answers: { ...answers(odd), ...displays } }),
  one("odd-gone", "gone", { answers: { ...answers(odd), ...displays } }),
  one("odd-no-history", "agents", { answers: { ...answers(odd), ...displays } }),
  at("all-look", { act: unfold("How alerts look") }),
  at("all-quiet", {
    answers: { ...answers(usual, {}, { quiet: { from: "22:00", to: "07:00" } }), ...displays },
    act: unfold("Quiet hours"),
  }),
];
