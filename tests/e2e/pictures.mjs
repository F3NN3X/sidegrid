// What the tests that draw widgets by themselves share: the page that pictures are made on, and what it says of them.
import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";
import { test } from "@playwright/test";
import { buildPicture } from "../../tools/picture.mjs";

const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css" };
export const widgets = readdirSync("builtin/widgets");
/** Set to a folder to have the pictures too. */
const { PICTURES } = process.env;
const FROM = "http://pictures.test";
let built;

/** Has the page ready for each test of a file. */
export function onPictures() {
  // Each takes minutes on GitHub, where the browser run is shared out over several machines.
  test.describe.configure({ mode: "parallel" });
  test.beforeAll(async () => {
    // It asks cargo for the themes, which waits for as long as the Rust steps of the check build something.
    test.setTimeout(300_000);
    built = mkdtempSync(join(tmpdir(), "sidegrid-pictures-"));
    await buildPicture(built);
  });
  test.afterAll(() => rmSync(built, { recursive: true, force: true }));
  test.beforeEach(async ({ page }) => {
    // It asks nobody for anything: what isn't in the folder isn't there.
    await page.route("**/*", (route) => {
      const { origin, pathname } = new URL(route.request().url());
      if (origin !== FROM) return route.abort();
      return route.fulfill({ body: readFileSync(join(built, pathname)), contentType: TYPES[extname(pathname)] });
    });
  });
}

/** Draws what the query says, and gives what the page says of it. */
export async function drawn(page, name, query) {
  await page.goto(`${FROM}/picture/index.html?${query}`);
  const said = await page.evaluate(() => window.pictures);
  if (PICTURES) await page.locator("#app").screenshot({ path: join(PICTURES, `${name}.png`) });
  return said;
}

/** What is wrong with it. What is dropped had no room, and only a name that nobody could have foreseen may be cut. */
const isWrong = ({ what, sample }) => !["dropped", "later"].includes(what) && !(what === "cut" && sample === "long");
export const wrong = async (...asked) => (await drawn(...asked)).filter(isWrong);
