import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";
import { expect, test } from "@playwright/test";
import { buildPicture } from "../../tools/picture.mjs";

/** Elements that aren't drawn yet, so the widgets with one of them aren't looked at. */
const LATER = /"(blocks|button|chart|clock|draw|fader|lamp|rings|share|spectrum|swatch|timeline|toggle|video)":/;
const widgets = readdirSync("builtin/widgets").filter(
  (name) => !LATER.test(JSON.stringify(JSON.parse(readFileSync(`builtin/widgets/${name}/widget.json`, "utf8")).view)),
);
/** Set to a folder to have the pictures too. */
const { PICTURES } = process.env;
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css" };
const FROM = "http://pictures.test";

let built;
test.beforeAll(async () => {
  built = mkdtempSync(join(tmpdir(), "sidegrid-pictures-"));
  await buildPicture(built);
});
test.afterAll(() => rmSync(built, { recursive: true, force: true }));

/** Draws what the query says, and gives what the page says of it. */
async function drawn(page, name, query) {
  await page.goto(`${FROM}/picture/index.html?${query}`);
  const said = await page.evaluate(() => window.pictures);
  if (PICTURES) await page.locator("#app").screenshot({ path: join(PICTURES, `${name}.png`) });
  return said;
}

/** What is wrong with it. What is dropped had no room, and only a name that nobody could have foreseen may be cut. */
const wrong = async (...asked) =>
  (await drawn(...asked)).filter(
    ({ what, sample }) => !["dropped", "later"].includes(what) && !(what === "cut" && sample === "long"),
  );

test.beforeEach(async ({ page }) => {
  // It asks nobody for anything: what isn't in the folder isn't there.
  await page.route("**/*", (route) => {
    const { origin, pathname } = new URL(route.request().url());
    if (origin !== FROM) return route.abort();
    return route.fulfill({ body: readFileSync(join(built, pathname)), contentType: TYPES[extname(pathname)] });
  });
});

test("every widget has room for what it shows, from its least size on", async ({ page }) => {
  const failed = [];
  page.on("pageerror", (error) => failed.push(error.message));
  page.on("console", (message) => message.type() === "error" && failed.push(message.text()));
  expect(widgets.length).toBeGreaterThan(14);
  for (const name of widgets) {
    failed.push(...(await wrong(page, name, `widget=sidegrid/${name}`)));
    failed.push(...(await wrong(page, `${name}-light`, `widget=sidegrid/${name}&palette=light&samples=usual,trouble`)));
  }
  for (const at of ["pc", "game"])
    failed.push(...(await wrong(page, `starter-${at}`, `screen=sidegrid/starter&page=${at}`)));
  expect(failed).toEqual([]);
});

/** The themes the checker is tried on, as their packages have them. */
const THEMES = ["f3nn3x.cyberspec/cyberspec", "f3nn3x.anime/anime"];
/**
 * What a theme that writes wider has no room for: the theme, the widget, its size and what, and with which values. It is held to exactly
 * these, so one more is a fault, and one that is gone is taken off the list.
 */
const NO_ROOM = JSON.parse(readFileSync("tests/e2e/picture.no-room.json", "utf8"));
/** What of these themes is still drawn in a plain way, or not at all, held to exactly this as well. */
const PLAIN = JSON.parse(readFileSync("tests/e2e/picture.plain.json", "utf8"));
const ROOMY = new Set(["dropped", "cut", "too small"]);

test("every widget is drawn in the other themes, with all the theme says that the page knows", async ({ page }) => {
  test.setTimeout(300_000);
  const [failed, noRoom, plain] = [[], new Map(), new Set()];
  const sort = (theme, widget, said) => {
    for (const one of said) {
      if (one.what === "plain") plain.add(`${theme} ${one.of}`);
      else if (one.what === "later") plain.add(`${widget} ${one.of}`);
      else if (!ROOMY.has(one.what)) failed.push(one);
      else {
        const key = `${theme} ${widget} ${one.size} ${one.what}`;
        noRoom.set(key, (noRoom.get(key) ?? new Set()).add(one.sample));
      }
    }
  };
  page.on("pageerror", (error) => failed.push(error.message));
  page.on("console", (message) => message.type() === "error" && failed.push(message.text()));
  for (const theme of THEMES) {
    const name = theme.split("/")[1];
    for (const widget of widgets) {
      const said = await drawn(page, `${widget}-${name}`, `widget=sidegrid/${widget}&theme=${theme}`);
      sort(name, widget, said);
    }
    const said = await drawn(page, `desk-${name}`, `desk=1&samples=usual&theme=${theme}`);
    sort(name, "desk", said);
  }
  expect(failed).toEqual([]);
  expect([...noRoom].map(([key, samples]) => `${key}: ${[...samples].sort().join(", ")}`).sort()).toEqual(NO_ROOM);
  expect([...plain].sort()).toEqual(PLAIN);
  expect(await wrong(page, "desk-classic", "desk=1&samples=usual")).toEqual([]);
});

test("only what makes room is dropped, and never a graph for a long name", async ({ page }) => {
  const gone = async (widget, size, samples) => {
    const said = await drawn(page, `${widget}-${size}`, `widget=sidegrid/${widget}&sizes=${size}&samples=${samples}`);
    return said.filter(({ what }) => what === "dropped").map(({ of }) => of);
  };
  expect(await gone("system", "900x300", "long")).toEqual([]);
  expect(await gone("system", "1200x700", "long")).toEqual([]);
  expect(await gone("fps", "800x160", "usual")).toEqual(["trend 1"]);
  expect(await gone("cpu", "220x700", "usual")).not.toContain("trend 4");
  // One smaller than its widget is made for is shown when all on it can be read.
  const narrow = await wrong(page, "values-narrow", 'widget=sidegrid/values&sizes=150x400&settings={"columns":1}');
  expect(narrow).toEqual([]);
});

test("a graph of a value that is many readings itself is drawn", async ({ page }) => {
  await drawn(page, "forecast-hours", "widget=sidegrid/forecast&sizes=756x432&samples=usual");
  const line = await page.locator(".trend .line").first().getAttribute("d");
  expect(line?.split("L").length).toBeGreaterThan(20);
});
