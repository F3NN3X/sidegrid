import { button, text } from "../made-up.mjs";

const card = (id, widget, at, settings) => ({ id, widget: `sidegrid/${widget}`, at, ...(settings && { settings }) });
const cards = [
  card("clock", "clock", [0, 0, 3, 6]),
  // Both are private: they show an example here.
  card("agenda", "agenda", [3, 0, 3, 6]),
  card("agents", "agents", [6, 0, 3, 6]),
  card("cpu", "cpu", [9, 0, 3, 3]),
  // Nobody can say what this one is.
  card("diary", "value", [9, 3, 3, 3], { value: "pkg.acme.box.home.diary" }),
];
const screen = {
  format: 1,
  title: "Seen from elsewhere",
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 6, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [{ id: "main", title: "Main", cards }],
};
/** One widget with a web page in it is Sidegrid's, and one the user's own. */
const outside = {
  ...screen,
  title: "With web pages",
  pages: [
    {
      id: "main",
      title: "Main",
      cards: [
        card("web", "web-page", [0, 0, 6, 6], { url: "https://pictures.example/" }),
        { ...card("own", "", [6, 0, 6, 6]), widget: "mine/page" },
      ],
    },
  ],
};
const page = { format: 1, title: "Our page", icon: "globe", view: { web: "https://pictures.example/", grow: 1 } };
const files = { "widgets/page": page, "screens/elsewhere": screen, "screens/outside": outside };
const display = {
  ...{ id: "desk", title: "Desk panel", connections: 1, paired: true, screen: "mine/elsewhere", page: "" },
  ...{ pages: [{ id: "main", title: "Main" }], locked: false, brightness: 80, island: false },
};
const answers = { "/api/displays": { displays: [display] } };
const inside = { elsewhere: "in", answers };
const choose = (id) => (p) => p.locator(`button[data-card="${id}"]`).click();

/** Shows this code, and never the name of the PC that runs this. */
const shows = async (p) => {
  await p.route("**/api/pair", (route) =>
    route.request().method() === "POST"
      ? route.fulfill({ json: { code: "BCDFGH", secret: "0", pc: "LIVING-ROOM" } })
      : route.fulfill({ status: 202, json: {} }),
  );
  await p.evaluate(() => sessionStorage.clear());
  await p.reload();
  await text("BCDFGH")(p).waitFor();
};
export const states = [
  { name: "code", elsewhere: "new", files, until: text("Edit from this PC"), act: shows },
  { name: "screens", at: "screens", ...inside, until: text("Your screens") },
  { name: "display", at: "screens/display/desk", ...inside, until: text("Edit screen") },
  { name: "edit", at: "edit/elsewhere", ...inside, until: text("Automatic display") },
  { name: "web-page", at: "edit/outside", ...inside, until: text("Automatic display"), act: choose("web") },
  { name: "own-page", at: "edit/outside", ...inside, until: text("Automatic display"), act: choose("own") },
  {
    name: "address",
    at: "edit/elsewhere",
    ...inside,
    until: text("Automatic display"),
    async act(p) {
      await p.getByRole("radio", { name: "Picture", exact: true }).click();
      await p.getByRole("dialog").getByRole("radio", { name: "Address" }).click();
    },
  },
  {
    name: "add",
    at: "edit/elsewhere",
    ...inside,
    until: text("Automatic display"),
    async act(p) {
      await button(p, "Add").click();
      await p.getByLabel("Search the widgets").fill("page");
      await p.waitForTimeout(1500);
    },
  },
  { name: "widget", at: "widgets", ...inside, until: text("Our page"), act: (p) => text("Our page")(p).click() },
  { name: "change", at: "builder/mine/page", ...inside, until: text("This widget can't be changed here") },
  { name: "rules", at: "rules", ...inside, until: text("This can only be done on the PC that runs Sidegrid.") },
  {
    name: "off",
    at: "screens",
    ...inside,
    until: text("Your screens"),
    act: async (p) => {
      await p.route("**/api/displays", (route) =>
        route.fulfill({ status: 403, json: { error: { code: "edit-off", say: "No." } } }),
      );
      await text("Remote editing disabled")(p).waitFor();
    },
  },
];
