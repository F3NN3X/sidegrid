// Theme: the themes on the user's own page, and what can be changed in one.
import { cpSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { button, LONG, text } from "../made-up.mjs";

const card = (id, at, settings) => ({ id, widget: `sidegrid/${id}`, at, ...(settings && { settings }) });
const main = {
  id: "main",
  title: "Main",
  icon: "home",
  cards: [
    card("glance", [0, 0, 12, 2]),
    card("system", [0, 2, 5, 6]),
    card("clock", [5, 2, 4, 6]),
    card("history", [9, 2, 3, 6]),
    card("cpu", [0, 8, 3, 4]),
    card("memory", [3, 8, 3, 4]),
    card("traffic", [6, 8, 3, 4]),
    card("drives", [9, 8, 3, 4]),
  ],
};
const screen = (title, theme, more = {}) => ({
  format: 1,
  title,
  size: { width: 1920, height: 720 },
  grid: { columns: 12, rows: 12, gap: 8, pad: 8 },
  theme,
  pages: [
    main,
    { id: "night", title: "Night", icon: "moon", cards: [{ ...card("clock", [0, 0, 6, 12]), id: "late" }] },
  ],
  pinned: [{ id: "rail", edge: "left", size: 72, rail: [{ pages: true }] }],
  ...more,
});
const PACKAGES = "crates/sidegrid-formats/tests/fixtures/packages";
const plain = {
  format: 1,
  title: "Plain",
  colors: { screen: "#f2efe8", card: "#ffffff", text: "#26221c", accent: "#b4532a" },
};
let own;
/** Two that do much, and one that gets a mistake later: at the start such a file is set aside. */
function before(folder) {
  const themes = join(folder, "mine/themes");
  for (const name of ["anime", "cyberspec"])
    cpSync(join(PACKAGES, `f3nn3x.${name}/themes/${name}`), join(themes, name), { recursive: true });
  mkdirSync(join(themes, "torn"), { recursive: true });
  writeFileSync(join(themes, "torn/theme.json"), JSON.stringify({ ...plain, title: "Torn" }));
  own = folder;
  // These were right, and then the theme was changed or went.
  const lost = {
    lost: screen("Lost", { use: "mine/plain", palette: "dusk", options: { gone: 3 } }),
    away: screen("Away", "mine/never"),
    torn: screen("Torn", "mine/torn"),
  };
  for (const [id, one] of Object.entries(lost)) {
    const own = join(folder, `mine/screens/theme-${id}`);
    mkdirSync(own, { recursive: true });
    writeFileSync(join(own, "screen.json"), JSON.stringify(one));
  }
}
const files = {
  "screens/theme-desk": screen("Desk", "sidegrid/classic"),
  "screens/theme-hall": screen("Hall", "sidegrid/classic"),
  "screens/theme-pages": screen("Kitchen", "mine/anime", {
    pages: [
      main,
      {
        id: "night",
        title: "Night",
        theme: "sidegrid/classic",
        cards: [{ ...card("clock", [0, 0, 6, 12]), id: "late" }],
      },
    ],
  }),
  "screens/theme-neon": screen("Neon", "mine/cyberspec", { background: { color: "#203050" } }),
  "screens/theme-long": screen(`${LONG}.`.slice(0, 60), "mine/long"),
  "themes/plain": plain,
  "themes/long": {
    format: 1,
    title: LONG.slice(0, 60),
    colors: { screen: "#10141c", card: "#18202c", text: "#e8edf5", accent: "#7fb2ff" },
    palettes: Array.from({ length: 12 }, (_, i) => ({
      id: `p${i}`,
      title: i === 2 ? LONG.slice(0, 40) : `Palette ${i + 1}`,
      colors: { accent: ["#ff7a7a", "#ffb37a", "#7affc3"][i % 3] },
    })),
  },
  "changes/mine%2Fcyberspec": {
    format: 1,
    theme: "mine/cyberspec",
    colors: { "": { text: "#5a5a66", accent: "#ff3ea5" } },
    styles: { card: { box: { corners: "cut 18" } }, title: { text: { case: "lower" } } },
  },
  "changes/mine%2Fplain": {
    format: 1,
    theme: "mine/plain",
    colors: { dusk: { accent: "#ffffff" }, "": { "my-brass": "#aa8844" } },
    effects: { off: ["Rain"] },
    hide: ["card/corner"],
  },
};

/** The page is drawn, and those pictures that are in view. */
const drawn = (p) => p.getByText(/^\d\d:\d\d:\d\d$/);
const details = (p) => p.getByRole("complementary", { name: "Details" });
/** A picture has its first values a moment after it is drawn. */
const rest = async (p) => {
  await details(p).getByRole("heading", { level: 2 }).waitFor();
  await p.waitForTimeout(1500);
};
const pick = (name) => async (p) => {
  await p.getByRole("radio", { name }).click();
  await button(p, "Keep it").waitFor();
  await rest(p);
};
const ask = (name) => async (p) => {
  await rest(p);
  await button(p, name).first().click();
  await p.getByRole("dialog").waitFor();
};
const askToDelete = async (p) => {
  await rest(p);
  await button(p, "File").click();
  await p.getByRole("menuitem", { name: "Delete this theme…" }).click();
  await p.getByRole("dialog").waitFor();
};
const at = (id) => `theme/theme-${id}/main`;

export const states = [
  { name: "usual", at: at("desk"), before, files, until: drawn, act: rest },
  { name: "changed", at: at("neon"), until: drawn, act: rest },
  {
    name: "changed-end",
    at: at("neon"),
    until: drawn,
    async act(p) {
      await rest(p);
      for (const name of ["Effects", "Ornaments", "Its files"])
        await details(p).getByText(name, { exact: true }).click();
    },
    open: (p) => details(p).evaluate((node) => node.scrollTo(0, 1e5)),
  },
  { name: "menu", at: at("neon"), until: drawn, act: rest, open: (p) => button(p, "File").click() },
  { name: "delete", at: at("neon"), until: drawn, act: askToDelete },
  {
    ...{ name: "deleted", at: at("neon"), until: drawn },
    async act(p) {
      // It isn't deleted for real: the others are to see it.
      await p.route("**/api/files/themes/*", (route) =>
        route.request().method() === "DELETE" ? route.fulfill({ status: 204 }) : route.fallback(),
      );
      await askToDelete(p);
      await p.getByRole("dialog").getByRole("button", { name: "Delete" }).click();
      await p.getByRole("button", { name: /^Take it back/ }).waitFor();
    },
  },
  { name: "trying", at: at("desk"), until: drawn, act: pick(/^Anime/i) },
  { name: "trying-own-background", at: at("neon"), until: drawn, act: pick(/^Plain/) },
  { name: "one-page", at: "theme/theme-pages/night", until: drawn, act: rest },
  {
    name: "part",
    at: at("neon"),
    until: drawn,
    async act(p) {
      await rest(p);
      await details(p).getByLabel("One part").selectOption("card");
      await rest(p);
    },
  },
  {
    name: "part-text",
    at: at("neon"),
    until: drawn,
    async act(p) {
      await rest(p);
      await details(p).getByLabel("One part").selectOption("title");
      await rest(p);
    },
  },
  { name: "waits", at: at("lost"), until: drawn, act: rest },
  { name: "gone", at: at("away"), until: drawn, act: rest },
  {
    name: "torn",
    at: at("torn"),
    until: drawn,
    async act(p) {
      writeFileSync(join(own, "mine/themes/torn/theme.json"), "{ half");
      await details(p).getByRole("alert").waitFor();
      await rest(p);
    },
  },
  { name: "much", at: at("long"), until: drawn, act: rest },
  { name: "save-as", at: at("neon"), until: drawn, act: ask("Save as theme") },
  { name: "others", at: at("neon"), until: drawn, act: ask("Put on other screens") },
  { name: "agent", at: at("desk"), until: drawn, act: ask("Make one with an agent") },
  {
    name: "agent-text",
    at: at("long"),
    until: drawn,
    async act(p) {
      await ask("Go on with an agent")(p);
      await button(p, "Get its folder ready").click();
      await p.getByLabel("The text").waitFor();
    },
  },
  {
    name: "none",
    answers: {
      "/api/parts": { widgets: [], themes: [], screens: [], commands: [], units: {}, scripts: false },
    },
    until: text("You have no screen yet"),
  },
];
