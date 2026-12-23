// Files: giving one away, and opening one that somebody gave.
import { button, LONG, text } from "../made-up.mjs";
import { hills, lay } from "./library.mjs";

const card = (id, at, more) => ({ id, widget: `sidegrid/${id}`, at, ...more });
const screen = (title, cards, more) => ({
  format: 1,
  title,
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 6, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [
    { id: "main", title: "Main", cards },
    { id: "night", title: "Night", cards: [{ ...card("clock", [0, 0, 6, 6]), id: "late" }] },
  ],
  ...more,
});
const given = screen("Workshop", [
  card("forecast", [0, 0, 4, 6], { connection: "attic" }),
  card("clock", [4, 0, 4, 6], { title: "https://nas.example/private" }),
  card("cpu", [8, 0, 4, 6], { tap: { screen: "mine/other" } }),
]);
const loose = (title) => screen(title, [card("forecast", [0, 0, 6, 6]), card("clock", [6, 0, 6, 6])]);

const drawn = text("Workshop");
/** What is chosen in the File menu. */
const file = (name) => async (p) => {
  await button(p, "File").click();
  if (name) await p.getByRole("menuitem", { name }).click();
};
/** Drops it on the window, or only holds it over it. */
const drop = (p, name, bytes, event = "drop") =>
  p.evaluate(
    ([name, data, event]) => {
      const dataTransfer = new DataTransfer();
      const bytes = Uint8Array.from(atob(data), (letter) => letter.charCodeAt(0));
      dataTransfer.items.add(new File([bytes], name));
      document.body.dispatchEvent(new DragEvent(event, { bubbles: true, cancelable: true, dataTransfer }));
    },
    [name, Buffer.from(bytes).toString("base64"), event],
  );
const at = "screens";
const until = text("Workshop");

const touched = screen("Touched", [
  card("clock", [0, 0, 6, 6], { tap: { do: "pkg.acme.nas.main.restart", with: { box: "one" } } }),
]);

/** What is added when the user has its alerts too: one of a card, and one that shows notifications. */
const alerts = [
  {
    id: "hot",
    title: "Processor is hot",
    severity: "warning",
    when: { value: "cpu.temp", above: 85 },
    highlight: ["cpu"],
  },
  { id: "mail", title: "Mail", severity: "info", notice: { apps: ["Mail"], has: "invoice" }, text: "{notice.title}" },
  { id: "full", title: "Memory is almost full", severity: "danger", when: { value: "mem.load", above: 90 } },
];
const places = {
  "/api/connections": {
    connections: ["Oslo", LONG.slice(0, 40)].map((title, i) => ({
      ...{ id: `place-${i}`, title, for: "weather", state: "ok", fields: {}, secrets: [], version: "1" },
    })),
  },
};
const outside = {
  ...loose("Outside"),
  pages: ["Morning", "Evening"].map((title) => ({
    id: title.toLowerCase(),
    title,
    cards: [{ ...card("forecast", [0, 0, 6, 6]), id: `weather-${title}`.toLowerCase() }],
  })),
  alerts: [{ ...alerts[0], highlight: undefined }, { ...alerts[1], notice: { has: "invoice" } }, alerts[2]],
};

const crossed = screen("Crossed", [card("clock", [0, 0, 6, 6]), card("cpu", [3, 0, 6, 6])]);

export const states = [
  {
    name: "action-gone",
    at: "edit/touched/main",
    files: { "screens/touched": touched },
    until: text("Touched"),
    act: async (p) => {
      await p.getByRole("button", { name: /^Clock, / }).click();
      const details = p.getByRole("complementary", { name: "Details" });
      await details.locator("summary", { hasText: "Tap, hold and swipe" }).click();
      await details.getByRole("list", { name: "When tapped" }).getByRole("button").first().click();
    },
    open: async (p) => {
      await button(p, "Install it in the Marketplace").scrollIntoViewIfNeeded();
    },
  },
  { name: "menu", at: "edit/workshop/main", files: { "screens/workshop": given }, until: drawn, open: file() },
  {
    name: "export-screen",
    at: "edit/workshop/main",
    until: drawn,
    act: async (p) => {
      await file("Export this screen…")(p);
      await text("Left out")(p).waitFor();
    },
  },
  {
    name: "export-alerts",
    at: "edit/workshop/main",
    files: { alerts: { format: 1, alerts } },
    until: drawn,
    act: async (p) => {
      await file("Export this screen…")(p);
      await p.getByRole("radio", { name: "All", exact: true }).click();
      await p.getByRole("region", { name: "In the file" }).getByText("Memory is almost full").waitFor();
    },
  },
  {
    name: "export-theme",
    at: "theme/workshop/main",
    until: drawn,
    act: async (p) => {
      await file("Export this theme…")(p);
      await p.getByRole("region", { name: "In the file" }).waitFor();
    },
  },
  {
    name: "export-not",
    at: "edit/workshop/main",
    until: drawn,
    answers: { "/api/export": "gone" },
    act: async (p) => {
      await file("Export this page…")(p);
      await p.getByRole("alert").waitFor();
    },
  },
  {
    name: "export-refused",
    at: "edit/crossed/main",
    // Sidegrid saves no such screen: somebody wrote it by hand.
    before: lay({ "mine/screens/crossed/screen.json": JSON.stringify(crossed) }),
    until: text("Crossed"),
    act: async (p) => {
      await file("Export this screen…")(p);
      await p.getByRole("alert").waitFor();
      await text("What is wrong")(p).click();
    },
  },
  { name: "held-over", at, until, act: (p) => drop(p, "desk.sidegrid", "", "dragover") },
  {
    name: "open-question",
    at,
    until,
    act: async (p) => {
      await drop(p, `${LONG}.json`, JSON.stringify({ ...loose("Living room"), font: "Barlow" }));
      await button(p, "Install").waitFor();
    },
  },
  {
    name: "open-connect",
    at,
    until,
    act: async (p) => {
      await drop(p, "garden.json", JSON.stringify(loose("Garden")));
      // It is there already the second time.
      const install = button(p, "Install");
      const add = button(p, "Add Garden to my screens");
      await install.or(add).waitFor();
      if (await install.isVisible()) await install.click();
      await add.waitFor();
    },
  },
  {
    name: "open-pages",
    at,
    until,
    answers: places,
    act: async (p) => {
      await drop(p, "outside.json", JSON.stringify(outside));
      // It is there already the second time.
      const install = button(p, "Install");
      const add = button(p, "Add Outside to my screens");
      await install.or(add).waitFor();
      if (await install.isVisible()) await install.click();
      await add.waitFor();
      await p.getByRole("checkbox", { name: "Choose it for each page" }).click();
    },
  },
  {
    name: "open-broken",
    at,
    until,
    act: async (p) => {
      const wrong = {
        ...loose("Broken"),
        pages: [{ id: "main", title: "Main", cards: [{ id: "a", at: [0, 0, 99, 1] }] }],
      };
      await drop(p, "broken.json", JSON.stringify(wrong));
      await p.getByRole("alert").waitFor();
      await text("What is wrong")(p).click();
    },
  },
  {
    name: "open-alone",
    at,
    until,
    act: async (p) => {
      const widget = { format: 1, title: "Drawn", icon: "cpu", script: "view.js", reads: ["cpu.load"] };
      await drop(p, "widget.json", JSON.stringify(widget));
      await p.getByRole("alert").waitFor();
      await text("What is wrong")(p).click();
    },
  },
  {
    name: "export-widget",
    at: "widgets/open/mine%2Fgiven",
    files: { "widgets/given": { format: 1, title: "My load", icon: "cpu", view: { number: "cpu.load", size: "XL" } } },
    until: (p) => button(p, "Export this widget…"),
    act: async (p) => {
      await button(p, "Export this widget…").click();
      await p.getByRole("region", { name: "In the file" }).waitFor();
    },
  },
  {
    name: "open-old",
    at,
    until,
    act: async (p) => {
      await drop(p, "old.json", JSON.stringify({ version: 1, pages: [], widgets: [] }));
      await p.getByRole("alert").waitFor();
    },
  },
  {
    name: "open-picture",
    at,
    until,
    act: async (p) => {
      await drop(p, "hills.png", hills(480, 270, 2));
      await button(p, "Add to the library").waitFor();
    },
  },
];
