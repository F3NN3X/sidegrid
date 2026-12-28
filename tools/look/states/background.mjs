import { copyFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { button, LONG, range, text } from "../made-up.mjs";
import { hills } from "./library.mjs";

const card = (id, widget, at, more) => ({ id, widget: `sidegrid/${widget}`, at, ...more });
const screen = (title, background, more, cards) => ({
  format: 1,
  title,
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 4, gap: 10, pad: 14 },
  theme: "sidegrid/classic",
  pages: [
    {
      id: "main",
      title: "Main",
      cards: cards ?? [
        card("clock", "clock", [0, 0, 4, 4]),
        card("cpu", "cpu", [4, 0, 3, 2]),
        card("memory", "memory", [4, 2, 3, 2]),
      ],
      ...(background && { background }),
    },
  ],
  ...more,
});
const through = { cards: { opacity: 35 } };
const files = {
  "screens/back-none": screen("Kitchen"),
  "screens/back-gradient": screen("Hall", {
    gradient: { from: "#1b2a49", to: "#7a2b4f", angle: 120 },
    tint: { color: "accent", by: 15 },
  }),
  "screens/back-picture": screen("Desk", { picture: "mine/evening.png", dim: 55, blur: 3, middle: [30, 70] }, through),
  "screens/back-hard": screen("Shelf", { picture: "mine/snow.png" }, { cards: { opacity: 5 } }),
  "screens/back-video": screen("Wall", { picture: "mine/clip.webm", speed: 0.5, dim: 20 }, through),
  "screens/back-card": screen("Music", undefined, undefined, [
    card("clock", "clock", [0, 0, 6, 4], { backdrop: { picture: "mine/evening.png", dim: 40, middle: [50, 80] } }),
  ]),
  "screens/back-player": screen("Player", undefined, undefined, [
    card("covered", "now-playing", [0, 0, 6, 2], { settings: { ground: "cover", drift: true } }),
    card("own", "now-playing", [0, 2, 6, 2], { settings: { ground: "picture" }, backdrop: { dim: 40 } }),
  ]),
};
const programs = {
  programs: [LONG, "Game launcher", "Music player", "Voice chat"].map((title, i) => ({ id: `p${i}`, title })),
};

/** In the panel the background is under the page's name. */
const group = (p) => p.getByRole("region", { name: "Background" });
const open = (p, name) => group(p).getByRole("button", { name }).click();
const dialog = (p) => p.getByRole("dialog");
const from = (p, name) => dialog(p).getByRole("radio", { name, exact: true }).click();
const state = (name, on, act, more) => ({
  name,
  at: `edit/${on}/main`,
  until: (p) => group(p).getByText("Card transparency"),
  act,
  ...more,
});
/** The picture beside it is drawn in its turn. */
const seen = (p) => dialog(p).locator(".host").first().waitFor();

export const states = [
  {
    ...state("none", "back-none"),
    files,
    before: (folder) => {
      const own = join(folder, "mine/files");
      mkdirSync(own, { recursive: true });
      const put = (name, bytes) => writeFileSync(join(own, name), bytes);
      put("evening.png", hills(960, 540, 1));
      put("snow.png", hills(960, 540, 9));
      put(`${LONG.toLowerCase().replaceAll(" ", "-").slice(0, 46)}.png`, hills(480, 270, 3));
      for (const i of range(24)) put(`trip-${i}.png`, hills(320, 180 + i * 10, i));
      put("home.svg", '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><path d="M0 9V4l4-4 5 4v5z"/></svg>');
      copyFileSync("tools/look/clip.webm", join(own, "clip.webm"));
    },
  },
  state("gradient", "back-gradient"),
  state("picture", "back-picture"),
  state("hard", "back-hard", (p) =>
    group(p)
      .getByText(/hard to read/)
      .waitFor(),
  ),
  state("video", "back-video", (p) => p.locator("video[data-there]").first().waitFor({ state: "attached" })),
  state("library", "back-picture", async (p) => {
    await open(p, /evening/);
    await seen(p);
  }),
  state("pc", "back-none", async (p) => {
    await group(p).getByRole("radio", { name: "Picture" }).click();
    await from(p, "This PC");
    await seen(p);
  }),
  state("value", "back-picture", async (p) => {
    await open(p, /evening/);
    await from(p, "Your values");
    await seen(p);
  }),
  state("refused", "back-none", async (p) => {
    await group(p).getByRole("radio", { name: "Picture" }).click();
    await from(p, "Address");
    // Nobody has this name, ever.
    await dialog(p).getByRole("textbox").fill("https://pictures.example/none.png");
    await button(p, "Use it").click();
    await dialog(p).getByRole("alert").waitFor({ timeout: 40_000 });
  }),
  {
    ...state("card", "back-card", async (p) => {
      await p.locator('button[data-card="clock"]').click();
      await p.getByText("Background picture").click();
      await p.getByText("Covered").waitFor();
    }),
  },
  state("card-choose", "back-card", async (p) => {
    await p.locator('button[data-card="clock"]').click();
    await p.getByText("Background picture").click();
    await p.getByRole("button", { name: /evening/ }).click();
    await seen(p);
  }),
  state("player", "back-player", async (p) => {
    await p.locator('button[data-card="covered"]').click();
    await group(p).getByText("Slow movement").scrollIntoViewIfNeeded();
  }),
  state("player-own", "back-player", async (p) => {
    await p.locator('button[data-card="own"]').click();
    await p.getByText("Background picture").click();
    await button(p, "Use only Background").scrollIntoViewIfNeeded();
  }),
  state(
    "programs",
    "back-card",
    async (p) => {
      await p.locator('button[data-card="clock"]').click();
      await p.getByText("Background picture").click();
      await p.getByRole("button", { name: /evening/ }).click();
      await from(p, "Programs");
      await text("Voice chat")(p).waitFor();
    },
    { answers: { "/api/programs": programs } },
  ),
];
