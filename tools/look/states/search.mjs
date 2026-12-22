import { LONG, range } from "../made-up.mjs";

const page = (id, title) => ({
  id,
  title,
  cards: [{ id: `${id}-clock`, widget: "sidegrid/clock", at: [0, 0, 4, 6] }],
});
const files = {
  "screens/looked": {
    format: 1,
    title: "Looked for",
    size: { width: 1920, height: 550 },
    grid: { columns: 12, rows: 12, gap: 8, pad: 8 },
    theme: "sidegrid/classic",
    pages: [page("main", "Main"), ...range(8).map((i) => page(`p${i}`, i === 0 ? LONG.slice(0, 40) : `Page ${i + 2}`))],
  },
};
const search = (page) => page.getByRole("dialog", { name: "Search" });
const opened = async (page, words) => {
  await page.getByRole("button", { name: /^Search \(/ }).click();
  await search(page)
    .getByRole("combobox")
    .fill(words ?? "");
};
const shortcuts = async (page) => {
  await page.keyboard.press("?");
  await page.getByRole("dialog", { name: "Shortcuts" }).waitFor();
};
const inEdit = {
  at: "edit/looked/main",
  until: (page) => page.getByRole("button", { name: "Preview" }),
};

export const states = [
  { name: "empty", files, ...inEdit, act: (page) => opened(page), until: inEdit.until },
  { name: "many", ...inEdit, act: (page) => opened(page, "pa") },
  { name: "nothing", ...inEdit, act: (page) => opened(page, "qqqqqq") },
  { name: "connect", ...inEdit, act: (page) => opened(page, "connect") },
  { name: "shortcuts", ...inEdit, act: shortcuts },
  { name: "tip", ...inEdit },
  {
    name: "pages",
    ...inEdit,
    act: (page) => page.getByRole("button", { name: "All pages" }).click(),
  },
];
