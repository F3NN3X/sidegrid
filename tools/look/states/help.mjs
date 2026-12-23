const articles = (page) => page.getByRole("searchbox", { name: "Search in Help" });
const press = async (page) => {
  await page.keyboard.press("F1");
  await articles(page).waitFor();
};
const files = {
  "screens/helped": {
    format: 1,
    title: "Desk",
    size: { width: 1920, height: 550 },
    grid: { columns: 12, rows: 6, gap: 8, pad: 8 },
    theme: "sidegrid/classic",
    pages: [
      {
        id: "main",
        title: "Main",
        cards: [
          { id: "clock", widget: "sidegrid/clock", at: [0, 0, 3, 6] },
          { id: "cpu", widget: "sidegrid/cpu", at: [3, 0, 4, 6] },
        ],
      },
    ],
  },
};
const inEdit = { at: "edit/helped/main", until: (page) => page.getByRole("button", { name: "Preview" }) };
const newScreen = (page) => page.getByRole("button", { name: "New screen" });
/** Its own window, at an article. */
const window = (name, at, more = {}) => ({ name: `window-${name}`, window: "help", at, until: articles, ...more });

export const states = [
  { name: "edit", files, ...inEdit, act: press },
  {
    name: "widget",
    ...inEdit,
    act: async (page) => {
      await page.locator('button[data-card="cpu"]').click();
      await press(page);
    },
  },
  {
    name: "list",
    at: "sources",
    until: (page) => page.getByRole("heading", { name: "Sensors of this PC" }),
    act: async (page) => {
      await press(page);
      await page.getByRole("button", { name: "All articles" }).click();
    },
  },
  {
    name: "over",
    at: "screens",
    until: newScreen,
    act: async (page) => {
      await newScreen(page).first().click();
      await page.getByRole("dialog", { name: "New screen" }).waitFor();
      await press(page);
    },
  },
  {
    name: "gone",
    at: "screens",
    until: newScreen,
    act: async (page) => {
      await page.route("**/assets/view-*.js", (route) => route.abort());
      await page.keyboard.press("F1");
      await page.getByRole("heading", { name: "Help can't be opened now" }).waitFor();
    },
  },
  window("edit", "edit"),
  window("shortcuts", "shortcuts"),
  window("nothing", "shows-nothing"),
  window("list", ""),
  window("found", "", { act: (page) => articles(page).fill("display") }),
  window("none", "", { act: (page) => articles(page).fill("qqqq") }),
];
