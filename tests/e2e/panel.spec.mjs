// A touchscreen that Sidegrid reads over USB. Recordings of a real one stand in its place, in a folder: none is ever looked for on the PC.
import { copyFileSync, mkdirSync, mkdtempSync, renameSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";
import { ownServer } from "./server.mjs";

let folder;
let plugged;
let server;

test.beforeAll(() => {
  test.setTimeout(600_000);
  folder = mkdtempSync(join(tmpdir(), "sidegrid-touchscreens-"));
  plugged = join(folder, "in");
  mkdirSync(plugged);
  server = ownServer("clock", { SIDEGRID_TOUCH: plugged });
});

test.afterAll(async () => {
  await server?.remove();
  rmSync(folder, { recursive: true, force: true });
});

const pullOut = () => rmSync(join(plugged, "one.jsonl"), { force: true });
/** It is played once from here, at its own pace. */
function plugIn(recording) {
  copyFileSync(`crates/sidegrid-touch/recordings/${recording}.jsonl`, join(folder, "next"));
  renameSync(join(folder, "next"), join(plugged, "one.jsonl"));
}

const dim = (value) => ({ do: "screen.brightness", with: { value } });
const widget = (view) => ({ format: 1, title: "Mine", icon: "cpu", view });
const card = (id, widget, at, more) => ({ id, widget: `mine/${widget}`, at, ...more });
/** A corner says with a tap which one it is, and with a hold the same and one less. */
const corner = (value, x, y) => card(`c${value}`, "plain", [x, y, 1, 1], { tap: dim(value), hold: dim(value - 1) });
const screen = {
  format: 1,
  title: "Bar",
  size: { width: 1920, height: 550 },
  grid: { columns: 2, rows: 2, gap: 8, pad: 0 },
  theme: "sidegrid/classic",
  pages: [
    {
      id: "one",
      title: "One",
      cards: [corner(90, 0, 0), corner(80, 1, 0), corner(70, 0, 1), corner(60, 1, 1)],
    },
    { id: "two", title: "Two", cards: [] },
  ],
};
/** So many that a finger is on one of them wherever it is. */
const slide = widget({ col: Array(12).fill({ bar: "screen.brightness", do: "screen.brightness" }) });

// Good test, it found this: a touch became a hold when the page heard of it late, and a calm double tap counted once.
test("a touchscreen over USB taps, holds, drags and swipes, and nothing stays pressed when it is gone", async ({
  page,
}) => {
  const token = await server.start();
  const { origin } = new URL(server.display());
  const headers = { Authorization: `Bearer ${token}` };
  const put = async (path, data) => {
    const etag = (await page.request.get(origin + path, { headers })).headers().etag;
    const which = etag ? { "If-Match": etag } : { "If-None-Match": "*" };
    const answer = await page.request.put(origin + path, { headers: { ...headers, ...which }, data });
    expect(answer.ok(), await answer.text()).toBe(true);
  };
  await put("/api/files/widgets/plain", widget({ text: "Plain" }));
  await put("/api/files/widgets/slide", slide);
  await put("/api/files/screens/bar", screen);
  const display = { id: "bar", title: "Bar", kind: "page", screen: "mine/bar", dots: true };
  const panel = { port: "one", width: 1920, height: 550 };
  await put("/api/files/displays", {
    format: 1,
    displays: [{ ...display, panel, touch: { show: ["strip", "dots"] } }],
  });
  const given = await page.request.post(`${origin}/api/displays/bar/address`, { headers });
  const { key: own } = await given.json();

  const [dims, turns] = [[], []];
  page.on("request", (request) => {
    const at = new URL(request.url()).pathname;
    if (at === "/api/do") dims.push(request.postDataJSON().with.value);
    if (at === "/api/touch" && request.postDataJSON().page) turns.push(request.postDataJSON().page);
  });
  await page.addInitScript(() => {
    window.ends = [];
    for (const name of ["pointerup", "pointercancel"])
      addEventListener(name, ({ isTrusted }) => isTrusted || window.ends.push(name), true);
  });
  await page.setViewportSize(screen.size);
  await page.goto(`${server.display()}#${own}`);
  await expect(page.locator(".body[data-fitted]")).toHaveCount(4);
  const strip = page.locator(".fault .strip");
  await expect(strip).toContainText("Touchscreen not found");
  const down = page.locator("[data-pressed]");
  const ends = () => page.evaluate(() => window.ends);

  // Each corner, and the last one twice.
  plugIn("tap");
  await expect(strip).toContainText("Touchscreen connected");
  await expect.poll(() => dims).toEqual([90, 80, 60, 70, 70]);
  await expect(strip).toContainText(/Tap at .* \d+ ms late/);
  expect(turns).toEqual([]);
  // The mouse goes on beside it.
  await page.locator('[data-card="c80"]').click();
  await expect.poll(() => dims.length).toBe(6);

  // In the middle of a hold it is pulled out.
  pullOut();
  await expect(strip).toContainText("Touchscreen not found");
  const before = await ends();
  plugIn("hold");
  await expect(down).not.toHaveCount(0);
  pullOut();
  await expect(down).toHaveCount(0);
  expect(await ends()).toEqual([...before, "pointercancel"]);
  await expect(strip).toContainText("Touchscreen not found");
  dims.length = 0;
  plugIn("hold");
  await expect.poll(() => dims.length).toBe(3);
  expect(dims.every((value) => value % 10 === 9)).toBe(true);
  await expect.poll(async () => (await ends()).length).toBe(before.length + 4);

  // Two fingers push along, slowly and far.
  pullOut();
  await expect(strip).toContainText("Touchscreen not found");
  plugIn("two-finger");
  await expect.poll(() => turns).toEqual(["two"]);
  pullOut();
  await expect(strip).toContainText("Touchscreen not found");
  const pushed = (await ends()).length;
  // Eight swipes, of which four go up or down. The first is at the last page already. The second one loses the glass for a moment, and is
  // still one: a slow one that goes far.
  dims.length = 0;
  plugIn("swipes");
  await expect.poll(async () => (await ends()).length).toBe(pushed + 8);
  await expect.poll(() => turns).toEqual(["two", "one", "two", "one"]);
  expect(dims).toEqual([]);

  // Where they begin on something that is dragged, they drag.
  const pages = [{ id: "one", title: "One", cards: [card("slide", "slide", [0, 0, 2, 2])] }, screen.pages[1]];
  await put("/api/files/screens/bar", { ...screen, pages });
  await expect(page.locator('[data-card="slide"] .body[data-fitted]')).toHaveCount(1);
  pullOut();
  await expect(strip).toContainText("Touchscreen not found");
  plugIn("swipes");
  await expect.poll(async () => (await ends()).length).toBe(pushed + 16);
  expect(turns).toHaveLength(4);
  expect(new Set(dims).size).toBeGreaterThan(4);
  // Two that push along as before, but what they are on is dragged, and then they spread.
  pullOut();
  await expect(strip).toContainText("Touchscreen not found");
  plugIn("two-finger");
  await expect(strip).toContainText("with 2 fingers");
  // One of the second two is off the glass three times, each for longer than a moment. Counted to the last one that goes.
  await expect.poll(async () => (await ends()).length).toBe(pushed + 22);
  expect(turns).toHaveLength(4);
  await expect(down).toHaveCount(0);
});

test("a list scrolls under such a finger, and a link that drops presses nothing", async ({ page }) => {
  let say;
  let asked = 0;
  let left = 0;
  const row = (_, i) => ({ id: `r${i}`, name: `Row ${i}` });
  const display = await madeUpDisplay({
    screen: {
      ...screen,
      size: { width: 800, height: 400 },
      pages: [{ id: "one", title: "One", cards: [card("rows", "rows", [0, 0, 2, 2])] }],
    },
    widgets: {
      "mine/rows": {
        ...slide,
        view: {
          repeat: "made.rows",
          overflow: "scroll",
          as: { col: [{ text: "{item.name}" }], box: "tile", tap: { do: "made.good", with: { how: "{item.name}" } } },
        },
      },
    },
    known: { "made.rows": { type: "list", key: "id", fields: { id: { type: "id" }, name: { type: "text" } } } },
    values: { "made.rows": Array.from({ length: 60 }, row) },
    more: { display: { panel: true }, commands: { "made.good": { title: "Good", with: { how: "text" } } } },
    serves: (request, answer) => {
      if (request.url !== "/api/panel") return false;
      asked++;
      answer.once("close", () => left++);
      answer.writeHead(200, { "content-type": "text/event-stream" });
      say = (...all) => {
        for (const one of all) answer.write(`data: ${JSON.stringify(one)}\n\n`);
      };
      say({ state: "connected" });
      return true;
    },
  });
  const finger = (is, x, y) => {
    const ms = Math.round(performance.now());
    return { fingers: [{ id: 7, is, x, y, ms }], ms };
  };
  const done = () => display.sent.filter(([path]) => path === "/api/do").length;
  try {
    await page.setViewportSize({ width: 800, height: 400 });
    await page.goto(display.address);
    await expect(page.getByText("Row 3", { exact: true })).toBeVisible();
    const list = page.locator('[data-overflow="scroll"] > .rows');
    const top = () => list.evaluate((node) => node.scrollTop);
    await expect.poll(() => say !== undefined).toBe(true);
    say(finger("down", 0.5, 0.8));
    for (const y of [0.7, 0.6, 0.5, 0.4]) {
      say(finger("move", 0.5, y));
      await page.evaluate(() => new Promise(requestAnimationFrame));
    }
    await expect.poll(top).toBeGreaterThan(100);
    say(finger("up", 0.5, 0.4));
    say(finger("down", 0.1, 0.5), finger("up", 0.1, 0.5));
    await expect.poll(done).toBe(1);
    // The very corner of the panel is on the page too.
    await page.evaluate(() => {
      window.corner = 0;
      addEventListener("pointerdown", () => window.corner++, { once: true });
    });
    say({ state: "connected", width: 800, height: 400 }, finger("down", 1, 1));
    await expect.poll(() => page.evaluate(() => window.corner)).toBe(1);
    // A page that isn't seen lets go of the fingers, also of one that is there, and has them again when it is.
    const turn = (isHidden) =>
      page.evaluate((isHidden) => {
        Object.defineProperty(document, "hidden", { configurable: true, get: () => isHidden });
        document.dispatchEvent(new Event("visibilitychange"));
      }, isHidden);
    say({ state: "connected" }, finger("down", 0.5, 0.5));
    await expect(page.locator("[data-pressed]")).not.toHaveCount(0);
    expect([asked, left]).toEqual([1, 0]);
    await turn(true);
    await expect(page.locator("[data-pressed]")).toHaveCount(0);
    await expect.poll(() => left).toBe(1);
    expect([asked, done()]).toEqual([1, 1]);
    await turn(false);
    await expect.poll(() => asked).toBe(2);
    // It is on a row when the link drops.
    say(finger("down", 0.5, 0.5));
    await expect(page.locator("[data-pressed]")).not.toHaveCount(0);
    display.leave();
    await expect(page.locator("[data-pressed]")).toHaveCount(0);
    expect(done()).toBe(1);
  } finally {
    await display.remove();
  }
});

test("a page that is busy reads a touch as it was, not as it hears of it", async ({ page }) => {
  let say;
  const how = (how) => ({ do: "made.good", with: { how } });
  const display = await madeUpDisplay({
    screen: {
      ...screen,
      pages: [
        { id: "one", title: "One", cards: [card("a", "plain", [0, 0, 1, 1], { tap: how("tap"), hold: how("hold") })] },
        screen.pages[1],
      ],
    },
    widgets: { "mine/plain": widget({ text: "Plain" }) },
    known: {},
    more: {
      display: { panel: true, dots: true, gestures: { three: { tap: how("three") } } },
      commands: { "made.good": { title: "Good", with: { how: "text" } } },
    },
    serves: (request, answer) => {
      if (request.url !== "/api/panel") return false;
      answer.writeHead(200, { "content-type": "text/event-stream" });
      say = (...all) => answer.write(all.map((one) => `data: ${JSON.stringify(one)}\n\n`).join(""));
      say({ state: "connected" });
      return true;
    },
  });
  const done = () => display.sent.filter(([path]) => path === "/api/do").map(([, { with: given }]) => given.how);
  const finger = (is, ms, x = 0.2) => ({ ms, fingers: [{ id: 7, is, x, y: 0.2, ms }] });
  const still = (ms) => ({ ms, fingers: [] });
  const ends = () => page.evaluate(() => window.ends);
  /** The page hears the first, and of the rest only when it has done nothing for longer than a hold. */
  const late = async (first, ...rest) => {
    const before = await page.evaluate(() => window.downs);
    say(first);
    await expect.poll(() => page.evaluate(() => window.downs)).toBe(before + 1);
    const busy = page.evaluate(() => {
      for (const until = performance.now() + 900; performance.now() < until; );
    });
    say(...rest);
    await busy;
  };
  try {
    await page.addInitScript(() => {
      [window.downs, window.ends] = [0, 0];
      addEventListener("pointerdown", () => window.downs++, true);
      addEventListener("pointerup", () => window.ends++, true);
    });
    await page.setViewportSize(screen.size);
    await page.goto(display.address);
    await expect(page.locator(".body[data-fitted]")).toHaveCount(1);
    await expect.poll(() => say !== undefined).toBe(true);
    // A short one is a tap, and one that nothing more is heard of is no hold yet.
    await late(finger("down", 1000), finger("up", 1080), still(1200));
    await expect.poll(done).toEqual(["tap"]);
    await late(finger("down", 3000), still(3400));
    expect(done()).toEqual(["tap"]);
    say(still(3600), finger("up", 3650), still(3800));
    await expect.poll(done).toEqual(["tap", "hold"]);
    // It loses the glass for a moment in the middle of a quick swipe, and is one finger and one swipe.
    const before = await ends();
    const moves = [0.7, 0.6, 0.5].map((x, i) => finger("move", 5020 + i * 20, x));
    await late(finger("down", 5000, 0.8), ...moves, finger("up", 5080, 0.45), finger("down", 5110, 0.42));
    say(finger("up", 5150, 0.2), still(5300));
    await expect.poll(ends).toBe(before + 1);
    const turns = () =>
      display.sent.filter(([path, { page }]) => path === "/api/touch" && page).map(([, { page }]) => page);
    await expect.poll(turns).toEqual(["two"]);
    expect(done()).toEqual(["tap", "hold"]);
    // Three that tap are for the display, so what they are on isn't clicked. One is.
    await page.evaluate(() => {
      window.clicks = 0;
      addEventListener("click", () => window.clicks++);
    });
    const three = (is, ms) => ({
      ms,
      fingers: [1, 2, 3].map((id) => ({ id, is, x: id / 5, y: 0.2, ms: ms + id * 10 })),
    });
    say(three("down", 7000), three("up", 7100), still(7300));
    await expect.poll(done).toEqual(["tap", "hold", "three"]);
    expect(await page.evaluate(() => window.clicks)).toBe(0);
    say(finger("down", 8000), finger("up", 8080), still(8200));
    await expect.poll(() => page.evaluate(() => window.clicks)).toBe(1);
  } finally {
    await display.remove();
  }
});
