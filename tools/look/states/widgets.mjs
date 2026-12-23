// Widgets: all there are, one closely, and what can be done with it.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { button, LONG, text } from "../made-up.mjs";

const card = (id, widget, at, settings) => ({ id, widget, at, ...(settings && { settings }) });
const screen = (title, theme, pages) => ({
  format: 1,
  title,
  size: { width: 1920, height: 720 },
  grid: { columns: 12, rows: 12, gap: 8, pad: 8 },
  theme,
  pages,
});
const gauge = {
  format: 1,
  title: "My gauge",
  about: "The processor as I like it.",
  icon: "cpu",
  size: { min: { width: 140, height: 120 }, usual: { width: 280, height: 220 } },
  view: { col: [{ gauge: "cpu.load", grow: 1 }, { text: "{cpu.temp}" }] },
};
const paper = {
  format: 1,
  title: "Paper",
  colors: { screen: "#f2efe8", card: "#ffffff", text: "#26221c", accent: "#b4532a" },
};
const main = {
  id: "main",
  title: "Main",
  cards: [card("cpu", "sidegrid/cpu", [0, 0, 6, 6]), card("own", "mine/look-gauge", [6, 0, 6, 6])],
};
const full = { id: "full", title: "Full", cards: [card("all", "sidegrid/clock", [0, 0, 12, 12])] };
const files = {
  "widgets/look-gauge": gauge,
  "widgets/look-long": { ...gauge, title: LONG.slice(0, 60), size: { ...gauge.size, min: { width: 40, height: 24 } } },
  "themes/look-paper": paper,
  "screens/look-desk": screen("Desk", "sidegrid/classic", [
    main,
    full,
    { id: "long", title: LONG.slice(0, 40), cards: [card("again", "mine/look-gauge", [0, 0, 4, 4])] },
  ]),
  "screens/look-kitchen": screen("Kitchen", "mine/look-paper", [{ ...full, id: "main", title: "Main" }]),
  "screens/look-tiny": {
    ...screen(LONG.slice(0, 60), "sidegrid/classic", [{ id: "main", title: "Main", cards: [] }]),
    size: { width: 160, height: 100 },
    grid: { columns: 2, rows: 1 },
  },
};
let own;
/** Right at the start, when a file with a mistake is set aside. It gets its mistake later. */
function before(folder) {
  own = folder;
  mkdirSync(join(folder, "mine/widgets/torn"), { recursive: true });
  writeFileSync(join(folder, "mine/widgets/torn/widget.json"), JSON.stringify({ ...gauge, title: "Torn" }));
}

const rack = {
  ...gauge,
  title: "Rack",
  about: "How a server in the rack does.",
  view: { col: [{ number: "this.load" }, { text: "{this.name}" }] },
};
const pack = (id, title, state) => ({ id, title, version: "1.0.0", author: "acme", state, kept: false, may: [] });
/** A package with a plugin that nothing is connected to, and one that can't be used. */
const packages = {
  "/api/parts": (own) => ({
    ...own,
    widgets: [...own.widgets, { name: "acme.rack/rack", version: "1", files: [], doc: rack }],
  }),
  "/api/packages": {
    packages: [
      pack("acme.rack", "Acme Rack", "ok"),
      pack("acme.box", "Acme Box", "changed"),
      pack("acme.old", LONG, "missing"),
    ],
  },
};

const until = (p) => p.locator("main [data-widget] .stage");
/** Milliseconds in which nothing in a tile changes: then its values are there. One that has none never says so. */
const QUIET = 600;
/** What is seen has been drawn, with its values. They come after it, and what says that there are none comes slowly. */
const drawn = (p) =>
  p.waitForFunction((quiet) => {
    const seen = document.querySelector("main").getBoundingClientRect();
    const tiles = [...document.querySelectorAll("main [data-widget] > span > span")].filter((tile) => {
      const { top, bottom } = tile.getBoundingClientRect();
      return bottom >= seen.top + 1 && top <= seen.bottom - 1;
    });
    const stages = tiles.map((tile) => tile.querySelector("[inert] .host")?.shadowRoot);
    const now = stages.map((stage) => stage?.innerHTML).join();
    if (!window.tiles || window.tiles.now !== now) window.tiles = { now, since: performance.now() };
    const isMoving = ({ effect, playState }) =>
      playState === "running" && effect.getComputedTiming().endTime !== Infinity;
    const closely = [...document.querySelectorAll("aside [inert] .host")].map((host) => host.shadowRoot);
    const isStill = [...stages, ...closely].every((stage) => stage && !stage.getAnimations().some(isMoving));
    return isStill && performance.now() - window.tiles.since > quiet;
  }, QUIET);
const usual = { until, open: drawn };
const choose = (name) => async (p) => {
  const tile = p.locator(`main [data-widget="${name}"]`);
  await tile.click();
  await p.getByRole("complementary", { name: "Details" }).locator("[inert]").first().waitFor();
};
const then =
  (...all) =>
  async (p) => {
    for (const one of all) await one(p);
  };
const press = (name) => (p) => button(p.getByRole("complementary", { name: "Details" }), name).click();
const size = (name) => (p) => p.getByRole("radio", { name, exact: true }).click();
const torn = async (p) => {
  mkdirSync(join(own, "mine/widgets/torn"), { recursive: true });
  writeFileSync(join(own, "mine/widgets/torn/widget.json"), "{ half");
  await text("These of yours can't be used now:")(p).waitFor();
};

export const states = [
  { name: "usual", files, before, ...usual },
  { name: "kind", at: "widgets/Games", ...usual },
  {
    // Batteries and the timer have nothing to show, and say so.
    name: "nothing-now",
    at: "widgets/This%20PC",
    ...usual,
  },
  { name: "nothing-timed", at: "widgets/Time%20and%20weather", ...usual },
  { name: "yours", at: "widgets/Your%20own", ...usual },
  { name: "found", ...usual, act: (p) => p.getByLabel("Search the widgets").fill("temperature") },
  {
    name: "not-found",
    ...usual,
    act: (p) => p.getByLabel("Search the widgets").fill("nothing at all"),
    open: undefined,
  },
  { name: "one", ...usual, act: choose("sidegrid/cpu") },
  { name: "one-smallest", ...usual, act: then(choose("sidegrid/cpu"), size("Smallest")) },
  {
    // It says it can do with less than it can.
    name: "one-grown",
    ...usual,
    act: then(choose("mine/look-long"), size("Smallest"), (p) =>
      p.waitForFunction(() =>
        /^(?!40 )\d+ × \d+ px$/.test(document.querySelector("aside [role=radiogroup] + small").textContent),
      ),
    ),
  },
  { name: "one-wide", ...usual, act: then(choose("sidegrid/history"), size("Wide")) },
  { name: "one-tall", ...usual, act: then(choose("sidegrid/strip"), size("Tall")) },
  { name: "one-own", ...usual, act: choose("mine/look-gauge") },
  {
    name: "one-theme",
    ...usual,
    act: then((p) => p.getByLabel("In the theme of").selectOption({ label: "Kitchen" }), choose("sidegrid/value")),
  },
  { name: "one-away", ...usual, act: choose("sidegrid/steam-profile") },
  { name: "packages", ...usual, answers: packages, act: choose("acme.rack/rack") },
  { name: "put", ...usual, act: then(choose("sidegrid/clock"), press("Put it on a page")) },
  {
    name: "put-no-room",
    ...usual,
    act: then(choose("sidegrid/system"), press("Put it on a page"), (p) =>
      p
        .getByRole("dialog")
        .getByRole("combobox")
        .selectOption({ label: LONG.slice(0, 60) }),
    ),
  },
  { name: "copy", ...usual, act: then(choose("sidegrid/cpu"), press("Make your own")) },
  { name: "delete", ...usual, act: then(choose("mine/look-gauge"), press("Delete")) },
  {
    name: "deleted",
    ...usual,
    async act(p) {
      await p.route("**/api/files/widgets/*", (route) =>
        route.request().method() === "DELETE" ? route.fulfill({ status: 204 }) : route.fallback(),
      );
      await choose("mine/look-long")(p);
      await press("Delete")(p);
      await button(p, `Take it back: ${LONG.slice(0, 60)}`).waitFor();
    },
  },
  { name: "broken", ...usual, act: torn },
  {
    name: "nothing-made",
    ...usual,
    answers: {
      "/api/parts": (own) => ({
        ...own,
        screens: [],
        widgets: own.widgets.filter(({ name }) => !name.startsWith("mine/")),
      }),
    },
    act: then(choose("sidegrid/clock"), press("Put it on a page")),
  },
  { name: "waiting", answers: { "/api/parts": "gone" }, until: (p) => p.getByRole("heading", { name: "Widgets" }) },
];
