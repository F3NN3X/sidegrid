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

/** A finger on the glass, at so many degrees round the middle of the dial: 0 is at its right, and it goes as a clock does. */
async function fingerOn(page) {
  const { x, y, width, height } = await page.locator(".ring").boundingBox();
  const client = await page.context().newCDPSession(page);
  const send = (type, touchPoints) => client.send("Input.dispatchTouchEvent", { type, touchPoints });
  const at = (degrees, far = 0.42) => {
    const round = (degrees * Math.PI) / 180;
    return {
      x: x + width * (0.5 + far * Math.cos(round)),
      y: y + height * (0.5 + far * Math.sin(round)),
      id: 1,
    };
  };
  return {
    down: (...where) => send("touchStart", [at(...where)]),
    to: (...where) => send("touchMove", [at(...where)]),
    up: () => send("touchEnd", []),
  };
}
const drawnAs = async (page, look, more, served) => {
  await pc.remove();
  const view = { col: [{ ...fader, look, ...more }] };
  pc = await madeUpDisplay({
    screen,
    widgets: { "mine/fader": { ...widgets["mine/fader"], view } },
    known: { ...known, "made.light": { unit: "K", min: 2200, max: 6500 } },
    values: { "made.volume": 50, "made.light": 3000 },
    ...served,
  });
  await page.goto(pc.address);
  await expect(page.locator(`.slide[data-style="${look.style}"]`)).toBeVisible();
};

test("a dial is turned along its ring from where it is, and a tap on it does nothing", async ({ page }) => {
  await drawnAs(page, { style: "dial", number: true });
  await expect(page.locator('.says [data-part="number"]').first()).toHaveText("50");
  const finger = await fingerOn(page);
  // Where 100 would be, and where 0 would be.
  for (const where of [44, 136]) {
    await finger.down(where);
    await finger.up();
  }
  await finger.down(44);
  await page.waitForTimeout(250);
  await finger.up();
  expect(pc.sent.filter(([, said]) => said.with)).toEqual([]);
  // 54 of its 270 degrees are 20 of 100, from wherever the finger came down.
  await finger.down(170);
  for (let by = 6; by <= 54; by += 6) await finger.to(170 + by);
  await expect(slider).toHaveValue("70");
  await expect(page.locator('.says [data-part="number"]').first()).toHaveText("70");
  // Straight through the middle to the other side it stays.
  await finger.to(224, 0.02);
  await finger.to(44);
  await finger.to(44 - 27);
  await expect(slider).toHaveValue("60");
  // At its end it stays, and goes back at once.
  for (let by = 0; by <= 200; by += 20) await finger.to(17 + by);
  await expect(slider).toHaveValue("100");
  await finger.to(217 - 27);
  await expect(slider).toHaveValue("90");
  await finger.up();
  await expect.poll(last).toBe(90);
  pc.set({ "made.volume": 90 });
  await slider.focus();
  await page.keyboard.press("ArrowDown");
  await expect.poll(last).toBe(85);
});

test("a value goes in the steps its source says, under a finger and with the keys", async ({ page }) => {
  const heat = { unit: "°C", format: "1", min: 5, max: 35.2, step: "made.steps" };
  const says = page.locator('.says [data-part="number"]').first();
  await drawnAs(
    page,
    { style: "dial", number: true },
    { step: undefined },
    { known: { "made.volume": heat, "made.steps": {} }, values: { "made.volume": 21.3, "made.steps": 0.5 } },
  );
  // What its source says is shown as it is, until somebody moves it.
  await expect(says).toHaveText("21.3");
  await expect(slider).toHaveValue("21.3");
  const finger = await fingerOn(page);
  await finger.down(170);
  for (let by = 3; by <= 45; by += 3) await finger.to(170 + by);
  await finger.up();
  await expect(says).toHaveText("26.5");
  await expect.poll(last).toBe(26.5);
  const sent = pc.sent.map(([, said]) => said.with?.value).filter((value) => value !== undefined);
  expect(sent.filter((value) => value % 0.5 !== 0)).toEqual([]);
  pc.set({ "made.volume": 26.5 });
  await slider.focus();
  await page.keyboard.press("ArrowUp");
  await expect.poll(last).toBe(27);
  await page.keyboard.press("End");
  await expect.poll(last).toBe(35.2);
  await expect(says).toHaveText("35.2");
  pc.set({ "made.volume": 35.2 });
  await page.keyboard.press("ArrowDown");
  await expect.poll(last).toBe(35);
  // A screen reader moves it by a little, as the browser does from between two steps.
  pc.set({ "made.volume": 35.2 });
  await expect(slider).toHaveValue("35.2");
  const little = (to) =>
    slider.evaluate((node, value) => {
      node.value = value;
      node.dispatchEvent(new Event("input", { bubbles: true }));
    }, String(to));
  await little(35.18);
  await expect.poll(last).toBe(35);
  pc.set({ "made.volume": 21.1 });
  await expect(slider).toHaveValue("21.1");
  await little(21.13);
  await expect.poll(last).toBe(21.5);
  // The wheel goes in them too, where the fader has no step of its own.
  pc.set({ "made.volume": 21.5 });
  await expect(slider).toHaveValue("21.5");
  await page.locator(".fader").hover();
  await page.mouse.wheel(0, -100);
  await expect.poll(last).toBe(22);
  // One that is no step is as if nothing said it.
  pc.set({ "made.volume": 20, "made.steps": 0 });
  await expect(says).toHaveText("20.0");
  await page.keyboard.press("ArrowUp");
  await expect.poll(last).toBe(20.1);
});

test("a dial goes on from what it says when the finger first turns it, not from when it came down", async ({
  page,
}) => {
  await drawnAs(page, { style: "dial" });
  const finger = await fingerOn(page);
  await finger.down(170);
  await page.waitForTimeout(250);
  pc.set({ "made.volume": 20 });
  await expect(slider).toHaveValue("20");
  await finger.to(170 + 27);
  await expect(slider).toHaveValue("30");
  await finger.up();
  await expect.poll(last).toBe(30);
});

test("a dial turns under a finger that is read over USB", async ({ page }) => {
  let say;
  await drawnAs(page, { style: "dial" }, undefined, {
    more: { display: { panel: true } },
    serves: (request, answer) => {
      if (request.url !== "/api/panel") return false;
      answer.writeHead(200, { "content-type": "text/event-stream" });
      say = (one) => answer.write(`data: ${JSON.stringify(one)}\n\n`);
      say({ state: "connected" });
      return true;
    },
  });
  await expect.poll(() => say !== undefined).toBe(true);
  const { x, y, width, height } = await page.locator(".ring").boundingBox();
  let ms = 1000;
  const finger = async (is, degrees) => {
    const round = (degrees * Math.PI) / 180;
    const at = [x + width * (0.5 + 0.42 * Math.cos(round)), y + height * (0.5 + 0.42 * Math.sin(round))];
    ms += 16;
    say({ ms, fingers: [{ id: 7, is, x: at[0] / 400, y: at[1] / 400, ms }] });
    await page.evaluate(() => new Promise(requestAnimationFrame));
  };
  await finger("down", 300);
  for (let by = 9; by <= 81; by += 9) await finger("move", 300 + by);
  await finger("up", 381);
  await expect.poll(last).toBe(80);
  await expect(slider).toHaveValue("80");
});

test("the number on a filled field can be read on what is filled and on the rest", async ({ page }) => {
  await drawnAs(page, { style: "fill", number: true });
  /** The contrast of each of its two with what is under it. */
  const read = () =>
    page.locator(".fader > .slide").evaluate((slide) => {
      const light = (node, what) => {
        const [r, g, b] = getComputedStyle(node)
          [what].match(/\d+/g)
          .map((part) => (part / 255 <= 0.03928 ? part / 3294.6 : ((part / 255 + 0.055) / 1.055) ** 2.4));
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
      };
      return [...slide.querySelectorAll('.says [data-part="number"]')].map((text) => {
        const on = text.closest(".says").parentElement;
        const [one, other] = [light(text, "color"), light(on, "backgroundColor")];
        return (Math.max(one, other) + 0.05) / (Math.min(one, other) + 0.05);
      });
    });
  await expect.poll(async () => Math.min(...(await read()))).toBeGreaterThanOrEqual(4.45);
  const { x, y, width, height } = await page.locator(".fader > .slide").boundingBox();
  await page.mouse.click(x + width / 2, y + height * 0.2);
  await expect(slider).toHaveValue("80");
});

test("a ramp of warmth goes from the lamp's lowest to its highest, and has a round knob when no style is said", async ({
  page,
}) => {
  await drawnAs(page, { style: "round", track: "warmth" }, { fader: "made.light", step: 100 });
  const ramp = await page.locator(".slide").evaluate((node) => node.style.getPropertyValue("--ramp").split(","));
  expect([ramp[0], ramp.at(-1)]).toEqual(["#ff9227", "#fffefa"]);
  await slider.focus();
  await page.keyboard.press("ArrowUp");
  await expect.poll(last).toBe(3100);
});
