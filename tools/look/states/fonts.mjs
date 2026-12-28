// The chooser of fonts, and a page in three of them. What Google would send is made up: nothing here asks it.
import { copyFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { button } from "../made-up.mjs";

const THEMES = "crates/sidegrid-formats/tests/fixtures/packages";
const FONTS = {
  "nunito.woff2": `${THEMES}/f3nn3x.anime/themes/anime/fonts/nunito-600.woff2`,
  "kode-mono.woff2": `${THEMES}/f3nn3x.cyberspec/themes/cyberspec/fonts/kode-mono-600.woff2`,
  "rajdhani.woff2": `${THEMES}/f3nn3x.cyberspec/themes/cyberspec/fonts/rajdhani-500.woff2`,
  "rajdhani-700.woff2": `${THEMES}/f3nn3x.cyberspec/themes/cyberspec/fonts/rajdhani-700.woff2`,
  "geist.woff2": "web/ui/fonts/geist.woff2",
};
function before(folder) {
  mkdirSync(join(folder, "mine/files"), { recursive: true });
  for (const [name, from] of Object.entries(FONTS)) copyFileSync(from, join(folder, "mine/files", name));
}
const card = (id, at) => ({ id, widget: `sidegrid/${id}`, at });
const screen = (title, theme, more = {}) => ({
  format: 1,
  title,
  size: { width: 1280, height: 480 },
  grid: { columns: 12, rows: 6, gap: 8, pad: 8 },
  theme,
  pages: [
    {
      id: "main",
      title: "Main",
      cards: [
        card("glance", [0, 0, 12, 2]),
        card("cpu", [0, 2, 4, 4]),
        card("clock", [4, 2, 4, 4]),
        card("system", [8, 2, 4, 4]),
      ],
    },
  ],
  ...more,
});
const plain = {
  format: 1,
  title: "Fonts",
  colors: { screen: "#101418", card: "#1a2027", text: "#f1f4f7", accent: "#4fb3a5" },
};
const files = {
  "themes/fonts-three": plain,
  "changes/mine%2Ffonts-three": {
    format: 1,
    theme: "mine/fonts-three",
    font: "nunito",
    styles: { number: { text: { font: "mine/rajdhani", weight: 700 } }, title: { text: { font: "mine/kode-mono" } } },
  },
  "screens/fonts-three": screen("Three fonts", "mine/fonts-three"),
  "screens/fonts-desk": screen("Desk", "sidegrid/classic"),
  "screens/fonts-gone": screen("Gone", "sidegrid/classic", { font: "long-gone" }),
};
const details = (p) => p.getByRole("complementary", { name: "Details" });
const drawn = (p) => details(p).getByText("Font of all text").first();
const rest = (p) => p.waitForTimeout(1500);
const own = (p) => details(p).getByRole("button", { name: "Font of all text" });
const open = async (p) => {
  await rest(p);
  await own(p).last().click();
  await p.getByRole("dialog").waitFor();
  await rest(p);
};
const google = async (p) => {
  await open(p);
  await p.getByRole("radio", { name: "Google" }).click();
  await p.getByRole("radio", { name: /^Roboto,/ }).waitFor();
};
const wanted = async (p) => {
  await google(p);
  await p.getByLabel("Search fonts").fill("jetbrains");
  await p.getByRole("radio", { name: /^JetBrains Mono,/ }).click();
};
const at = "theme/fonts-desk/main";

export const states = [
  { name: "three", at: "theme/fonts-three/main", before, files, until: drawn, act: rest },
  {
    name: "part",
    at: "theme/fonts-three/main",
    until: drawn,
    async act(p) {
      await rest(p);
      await details(p).getByLabel("One part").selectOption("number");
      await details(p)
        .getByRole("button", { name: /^Font / })
        .click();
      await p.getByRole("dialog").waitFor();
      await rest(p);
    },
  },
  {
    name: "yours",
    at,
    until: drawn,
    async act(p) {
      await open(p);
      await p.getByRole("radio", { name: /^Rajdhani,/ }).click();
      await rest(p);
    },
  },
  { name: "google", at, until: drawn, act: google },
  { name: "wanted", at, until: drawn, act: wanted },
  {
    name: "refused",
    at,
    answers: {
      "/api/fonts": {
        refuses: {
          code: "font",
          say: "The font didn't come from Google: it could not be reached. Nothing was changed.",
        },
      },
    },
    until: drawn,
    async act(p) {
      await wanted(p);
      await button(p, "Download from Google").click();
      await p.getByText(/could not be reached/).waitFor();
    },
  },
  { name: "gone", at: "theme/fonts-gone/main", until: drawn, act: open },
  {
    name: "library",
    at: "library/font",
    until: (p) => p.locator("li[data-name]"),
    async act(p) {
      await p.locator('li[data-name="rajdhani.woff2"]').getByRole("button").click();
      await rest(p);
    },
  },
];
