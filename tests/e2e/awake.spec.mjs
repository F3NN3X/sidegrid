import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";

const screen = {
  ...{ title: "Desk", size: { width: 400, height: 240 }, grid: { columns: 1, rows: 1 }, theme: "sidegrid/classic" },
  pages: [{ id: "one", title: "One", cards: [{ id: "word", widget: "made/word", at: [0, 0, 1, 1] }] }],
};
const shown = (awake) =>
  madeUpDisplay({
    ...{
      screen,
      known: { "made.word": { type: "text" } },
      values: { "made.word": "word" },
      more: { display: { awake } },
    },
    widgets: { "made/word": { title: "Word", view: { text: "Word" } } },
  });
/** As at an http address, which this one isn't to a browser: it is on this PC. */
const asAtHttp = (page) => page.addInitScript(() => delete Navigator.prototype.wakeLock);
const see = (page, hidden) =>
  page.evaluate((hidden) => {
    Object.defineProperty(document, "hidden", { configurable: true, get: () => hidden });
    document.dispatchEvent(new Event("visibilitychange"));
  }, hidden);

test("without a wake lock a picture without sound keeps the device awake, only while it is seen", async ({ page }) => {
  await asAtHttp(page);
  const display = await shown(true);
  await page.goto(display.address);
  const plays = () =>
    page.evaluate(() => {
      const all = [...document.querySelectorAll("video")];
      return all.map((v) => [
        v.paused,
        v.muted,
        v.srcObject
          .getTracks()
          .map((track) => track.kind)
          .join(),
      ]);
    });
  await expect.poll(plays).toEqual([[false, true, "video"]]);
  // It is under all there is to see and to touch.
  const lies = () => {
    const { zIndex, pointerEvents } = getComputedStyle(document.querySelector("video"));
    return [zIndex, pointerEvents];
  };
  expect(await page.evaluate(lies)).toEqual(["-1", "none"]);
  await see(page, true);
  await expect.poll(plays).toEqual([]);
  await see(page, false);
  await expect.poll(plays).toHaveLength(1);
  display.put({ display: { awake: false } });
  await expect.poll(plays).toEqual([]);
  await display.remove();
});

test("a browser that can't keep the device awake says so", async ({ page }) => {
  await asAtHttp(page);
  await page.addInitScript(() => {
    HTMLMediaElement.prototype.play = () => Promise.reject(new DOMException("no", "NotAllowedError"));
  });
  const display = await shown(true);
  await page.goto(display.address);
  await expect(page.getByText("Can't keep this device awake")).toBeVisible();
  await expect(page.locator("video")).toHaveCount(0);
  await display.remove();
});
