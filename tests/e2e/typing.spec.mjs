// Typing on a display, and the search in Spotify that it is for. The server here says only what the test has it say.
import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";

const NAME = "sidegrid/playlists-spotify";
const widget = JSON.parse(readFileSync("builtin/widgets/playlists-spotify/widget.json", "utf8"));
const song = (title) => ({ kind: "song", uri: `spotify:track:${title}`, title, by: "Low Tide" });

const screen = {
  ...{ format: 1, title: "Desk", size: { width: 800, height: 480 }, grid: { columns: 1, rows: 1 } },
  theme: "sidegrid/classic",
  pages: [{ id: "one", title: "One", cards: [{ id: "a", widget: NAME, at: [0, 0, 1, 1] }] }],
};

let pc;
/** The words that were searched for, and how to answer each. */
let searches;
const played = () => pc.sent.flatMap(([path, { play }]) => (path === "/api/search" && play ? [play] : []));

test.beforeEach(async ({ page }) => {
  searches = [];
  pc = await madeUpDisplay({
    screen,
    widgets: { [NAME]: widget },
    known: { "spotify.on": { type: "bool" } },
    values: { "spotify.on": false },
    more: {
      name: "mine/desk",
      units: { ...{ temperature: "C", wind: "m/s", clock: "24", showSeconds: true, date: "en-GB" }, language: "nb-NO" },
    },
    said: (path, { find }) =>
      path === "/api/search" && find !== undefined
        ? new Promise((answer) => searches.push({ find, answer: (...all) => answer(all) }))
        : [202],
  });
  await page.setViewportSize({ width: 800, height: 480 });
});
test.afterEach(() => pc.remove());

const key = (page, name) => page.getByRole("dialog").getByRole("button", { name, exact: true });
async function open(page, isInApp) {
  if (isInApp)
    await page.addInitScript(() => {
      window.__TAURI_INTERNALS__ = { invoke: () => Promise.reject(new Error("nothing here")) };
    });
  await page.goto(pc.address);
  await page.getByRole("button", { name: "search", exact: true }).click();
  await expect(page.getByRole("dialog")).toBeVisible();
}

test("in a window of the app the keys type what they show, and what is found plays by itself", async ({ page }) => {
  const ended = [];
  page.on("requestfailed", (request) => ended.push(request.postDataJSON()?.find));
  await open(page, true);
  await expect(page.locator("input")).toHaveCount(0);
  const words = page.locator(".search-words");
  for (const letter of "blåø") await key(page, letter).click();
  await key(page, "Space").click();
  await key(page, "123").click();
  await key(page, "7").click();
  await expect(words).toHaveText("blåø 7");
  await key(page, "Delete").click();
  await expect(words).toHaveText("blåø ");
  await key(page, "Accents").click();
  await key(page, "é").click();
  await expect(words).toHaveText("blåø é");
  // Held, it goes on until nothing is left.
  await key(page, "Delete").hover();
  await page.mouse.down();
  await expect(words).toHaveText("Search in Spotify");
  await page.mouse.up();
  // With nothing typed nothing is asked.
  await key(page, "Search").click();
  expect(searches).toEqual([]);

  await key(page, "123").click();
  await key(page, "1").click();
  await key(page, "Search").click();
  await expect.poll(() => searches.length).toBe(1);
  await key(page, "2").click();
  // The same key again within 80 ms is a finger that bounces.
  await page.waitForTimeout(100);
  await key(page, "Search").click();
  await expect.poll(() => searches.map(({ find }) => find)).toEqual(["1", "12"]);
  // Nobody waits for the first any more, and it holds up nothing.
  await expect.poll(() => ended, { timeout: 3000 }).toEqual(["1"]);
  // The first one's answer comes last, and is of no use any more.
  searches[1].answer(200, { found: [song("Second")] });
  await expect(page.locator(".found")).toHaveText(["SecondLow Tide"]);
  searches[0].answer(200, { found: [song("First")] });
  await page.locator(".found").click();
  await expect.poll(played).toEqual(["spotify:track:Second"]);
  await expect(page.locator(".found")).toHaveText(["SecondLow Tide"]);

  // Closed, nothing of it is left.
  await key(page, "Close").click();
  await page.getByRole("button", { name: "search", exact: true }).click();
  await expect(words).toHaveText("Search in Spotify");
  await expect(page.locator(".found")).toHaveCount(0);
});

test("in a browser it is a field for the keyboard there is, and a break is said", async ({ page }) => {
  await open(page, false);
  const field = page.getByRole("searchbox");
  await expect(key(page, "q")).toHaveCount(0);
  // A long press there opens the device's own menu, which is how somebody pastes.
  await field.click();
  const isKept = await field.evaluate((node) =>
    node.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, composed: true })),
  );
  expect(isKept).toBe(true);
  await field.fill("rain and wind");
  await field.press("Enter");
  await expect.poll(() => searches.length).toBe(1);
  expect(searches[0].find).toBe("rain and wind");
  searches[0].answer(502, { error: { code: "failed", say: "Spotify wants a break until 14:20." } });
  await expect(page.getByRole("dialog").getByRole("status")).toHaveText("Spotify wants a break until 14:20.");
  // For a browser that has none.
  await key(page, "Keys").click();
  await key(page, "q").click();
  await expect(page.locator(".search-words")).toHaveText("rain and windq");
});

test("it closes by itself when nobody touches it for a minute", async ({ page }) => {
  await page.clock.install();
  await open(page, true);
  await key(page, "q").click();
  await page.clock.runFor(50_000);
  await key(page, "w").click();
  await page.clock.runFor(50_000);
  await expect(page.locator(".search-words")).toHaveText("qw");
  await page.clock.runFor(20_000);
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("it goes with its screen, also when the page of the next one has the same id", async ({ page }) => {
  await open(page, true);
  await key(page, "q").click();
  pc.put({ name: "mine/other", screen: { ...screen, title: "Other" } });
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("it goes when the display dims", async ({ page }) => {
  await open(page, true);
  pc.say("power", { brightness: 20, idle: true });
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("a small display: a key that is held is no hold on the mark over it, and the letters stay as they were", async ({
  page,
}) => {
  await page.setViewportSize({ width: 480, height: 320 });
  await open(page, true);
  pc.say("page", { page: "one", locked: true });
  await expect(page.locator(".mark")).toBeVisible();
  const mark = await page.locator(".mark").boundingBox();
  for (const name of ["Delete", "Search"]) {
    const held = await key(page, name).boundingBox();
    await page.mouse.move(held.x + held.width / 2, held.y + held.height - 3);
    expect(held.y + held.height - 3).toBeGreaterThan(mark.y);
    await page.mouse.down();
    await page.waitForTimeout(1500);
    await expect(page.locator(".mark[data-held]")).toHaveCount(0);
    await page.mouse.up();
  }
  expect(pc.sent.filter(([path]) => path === "/api/do")).toEqual([]);

  await key(page, "Accents").click();
  await key(page, "é").click();
  await key(page, "Search").click();
  await expect.poll(() => searches.length).toBe(1);
  searches[0].answer(200, { found: [song("One")] });
  await expect(page.locator(".found")).toBeVisible();
  await expect(page.getByRole("dialog").getByRole("status")).toHaveText("1 result");
  await expect(key(page, "é")).toHaveCount(0);
  await key(page, "Change search: é").click();
  await expect(key(page, "é")).toBeVisible();
});

test.describe("in a browser whose language has no keys", () => {
  test.use({ locale: "ja-JP" });
  test("what is typed can still be searched for", async ({ page }) => {
    await open(page, false);
    await page.getByRole("searchbox").fill("rain");
    await key(page, "Keys").click();
    await expect(key(page, "Use Latin letters")).toBeVisible();
    await key(page, "Search").click();
    await expect.poll(() => searches.map(({ find }) => find)).toEqual(["rain"]);
  });
});
