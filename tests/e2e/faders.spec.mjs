import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";

const fader = { fader: "made.volume", do: "made.set", step: 5, grow: 1 };
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 400, height: 400 },
  grid: { columns: 1, rows: 1, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [{ id: "one", title: "One", cards: [{ id: "a", widget: "mine/fader", at: [0, 0, 1, 1] }] }],
};
const widgets = { "mine/fader": { format: 1, title: "Mine", icon: "cpu", view: { col: [fader] } } };
const known = { "made.volume": { unit: "%", min: 0, max: 100 } };

let pc;
let slider;
test.beforeEach(async ({ page }) => {
  pc = await madeUpDisplay({ screen, widgets, known, values: { "made.volume": 50 } });
  await page.setViewportSize({ width: 400, height: 400 });
  await page.goto(pc.address);
  slider = page.locator(".fader input");
  await expect(slider).toHaveValue("50");
});
test.afterEach(() => pc.remove());

/** What it was set to last, by the server. */
const last = () => pc.sent.map(([, said]) => said.with?.value).findLast((value) => value !== undefined);

test("one notch of the wheel is one step, however a browser says it, and small ones add up", async ({ page }) => {
  /** `at` is when it is said to be turned, in milliseconds. */
  const turn = (all) =>
    page.locator(".fader").evaluate((node, given) => {
      for (const { at = 0, ...one } of given) {
        const event = new WheelEvent("wheel", { bubbles: true, cancelable: true, ...one });
        Object.defineProperty(event, "timeStamp", { value: 1000 + at });
        node.dispatchEvent(event);
      }
    }, all);
  let now = 50;
  for (const [i, notch] of [
    { deltaY: -80 },
    { deltaY: -100 },
    { deltaY: -120 },
    { deltaY: -3, deltaMode: 1 },
    { deltaY: -33, wheelDeltaY: 120 },
  ].entries()) {
    await turn([{ ...notch, at: i * 500 }]);
    now += 5;
    await expect(slider, JSON.stringify(notch)).toHaveValue(String(now));
    await expect.poll(last).toBe(now);
    pc.set({ "made.volume": now });
  }
  await turn(Array.from({ length: 10 }, (_, i) => ({ deltaY: 10, at: 3000 + i * 16 })));
  await expect(slider).toHaveValue(String(now - 5));
  // What is left of a move is forgotten after a pause.
  await turn([
    { deltaY: 40, at: 5000 },
    { deltaY: 40, at: 5016 },
    { deltaY: 40, at: 9000 },
  ]);
  await expect(slider).toHaveValue(String(now - 5));
});

test("an arrow key moves it by its step, and with Alt, Ctrl or the Windows key it is not for the fader", async ({
  page,
}) => {
  await slider.focus();
  await page.keyboard.press("ArrowUp");
  await expect(slider).toHaveValue("55");
  await expect.poll(last).toBe(55);
  await page.evaluate(() => {
    window.taken = [];
    addEventListener("keydown", ({ key, defaultPrevented }) => {
      if (key.startsWith("Arrow")) window.taken.push(defaultPrevented);
    });
  });
  for (const key of ["Alt", "Control", "Meta"]) await page.keyboard.press(`${key}+ArrowUp`);
  expect(await page.evaluate(() => window.taken)).toEqual([false, false, false]);
  await expect(slider).toHaveValue("55");
  expect(last()).toBe(55);
  await page.keyboard.press("ArrowDown");
  await expect(slider).toHaveValue("50");
});
