import { button, LONG, range } from "../made-up.mjs";

// History under Rules, and the ways to the alerts from elsewhere: "Warn me", the badge on Rules, the status panel and search.
const now = Date.now();
const hot = {
  id: "hot",
  title: "Graphics card is hot",
  severity: "warning",
  when: { value: "gpu.temp", above: 85 },
  text: "{alert.value}",
};
const file = { format: 1, alerts: [hot, { ...hot, id: "long", title: LONG.slice(0, 60), severity: "danger" }] };
const full = range(300).map((i) => ({ ...hot, id: `hot-${i}`, title: `Alert ${i + 1}` }));
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 12, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [{ id: "main", title: "Main", cards: [{ id: "gpu", widget: "sidegrid/gpu", at: [0, 0, 6, 12] }] }],
};

const row = (alert, minutes, more) => ({
  alert,
  title: "Graphics card is hot",
  severity: "warning",
  text: { template: "{gpu.temp}", values: [{ name: "gpu.temp", value: 88, unit: "°C" }] },
  started: now - minutes * 60_000,
  ended: now - (minutes - 3) * 60_000,
  quiet: false,
  test: false,
  ...more,
});
const words = (template) => ({ template, values: [] });
const few = [
  row("hot", 4, { ended: undefined }),
  row("long", 30, { title: LONG.slice(0, 60), severity: "danger", text: words(LONG), seen: now - 28 * 60_000 }),
  row("hot", 90, { why: "over" }),
  row("hot", 200, { why: "over", test: true }),
  row("gone", 1500, { title: "Mail", severity: "info", text: words("=An invoice came"), why: "removed" }),
  row("gone", 3000, { title: "Network is gone", severity: "danger", text: words("Network is gone"), why: "stopped" }),
  row("hot", 4000, { why: "quiet", quiet: true }),
];
const many = range(200).map((i) =>
  row("hot", 10 + i * 17, { title: i % 9 === 4 ? LONG.slice(0, 60) : `Alert ${i + 1}`, why: "over" }),
);

const display = (id, title, more) => ({
  ...{ id, title, paired: true, connections: 1, screen: "mine/looked-desk", page: "main", locked: false },
  ...{ pages: [{ id: "main", title: "Main" }], brightness: 100, island: true, ...more },
});
const displays = {
  "/api/displays": { displays: [display("left", "Desk panel"), display("hall", LONG.slice(0, 50), { locked: true })] },
};
const open = (id) => ({ id, name: id, state: "warning", since: now });
const wrong = {
  "/api/live": {
    events: `event: values\ndata: ${JSON.stringify({ at: now, set: { alerts: [open("a"), open("b")], "gpu.temp": 72 } })}\n\n`,
  },
};
const said = (history, more) => ({
  "/api/files/alerts": file,
  "/api/alerts": { open: [], history, alerts: [], ...more },
  ...displays,
});

const files = { "screens/looked-desk": screen };
const at = (name, more) => ({
  name,
  at: "rules/history",
  answers: { ...said(few), ...wrong },
  until: (p) => p.getByRole("list", { name: "History" }),
  ...more,
});
const search = (words) => async (p) => {
  await p.getByRole("button", { name: /^Search \(/ }).click();
  await p.getByRole("dialog", { name: "Search" }).getByRole("combobox").fill(words);
};

export const states = [
  at("usual", { files }),
  at("tries", { act: (p) => p.getByRole("switch", { name: "Include tests" }).click() }),
  at("none-of-these", {
    answers: said([row("hot", 4, { why: "over" })]),
    act: (p) => p.getByRole("radio", { name: "Info" }).click(),
  }),
  at("empty", { answers: said([]), until: (p) => p.getByText("No alerts yet") }),
  at("many", { answers: said(many) }),
  at("gone", { answers: { ...said(few), "/api/alerts": "gone" }, until: (p) => p.getByText("Server not responding") }),
  at("status", { open: (p) => button(p, "Live on 2 displays").click() }),
  at("status-muted", {
    answers: { ...said(few, { muted: now + 1_800_000 }), ...wrong },
    open: (p) => button(p, "Live on 2 displays").click(),
  }),
  at("search-lock", { act: search("page") }),
  at("search-mute", { act: search("mute") }),
  at("warn-value", {
    at: "sources/values/open/gpu.temp",
    until: (p) => button(p, "Create alert"),
  }),
  at("warn-new", {
    at: "rules/alerts/new/gpu.temp",
    until: (p) => button(p, "Add the alert"),
  }),
  at("warn-nobody", {
    at: "rules/alerts/new/game.fps",
    until: (p) => p.getByText("Enter a threshold"),
  }),
  at("warn-full", {
    at: "rules/alerts/new/gpu.temp",
    answers: { ...said(few), ...wrong, "/api/files/alerts": { ...file, alerts: full } },
    until: (p) => p.getByText("there is no room"),
  }),
  at("warn-menu", {
    at: "edit/looked-desk/main",
    until: (p) => p.locator('button[data-card="gpu"]'),
    open: async (p) => {
      await p.locator('button[data-card="gpu"]').click({ button: "right" });
      await p.getByRole("menuitem", { name: "Create alert…" }).waitFor();
    },
  }),
];
