// A site that keeps the user signed in. The app is made up: it says how each site is, and hears where they are and what is done on them. What
// is behind our page can't be seen here, so a hole in it is looked for in a picture without a background. The engine itself is not in this.
import { createServer } from "node:http";
import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";
import { listen } from "./server.mjs";

const text = { template: "Look", values: [] };
const alert = {
  ...{ id: "x 1", alert: "x", title: "High", severity: "danger", text, since: 0, left: 60_000, test: false },
  look: { style: "card", at: "c", behind: "nothing", size: "M" },
};
const how = (how) => ({ do: "made.good", with: { how } });

/** `answers`: how the site is, as the app says it. Without it the page is in a browser. */
async function opened(page, answers, more) {
  const site = createServer((_, answer) =>
    answer.writeHead(200, { "content-type": "text/html" }).end("<!doctype html>Closed frame"),
  );
  await listen(site);
  const origin = `http://127.0.0.1:${site.address().port}`;
  const widget = (view) => ({ format: 1, title: "Mine", icon: "cpu", view });
  const cards = [
    { id: "web", widget: "mine/web", at: [0, 0, 3, 1] },
    { id: "own", widget: "mine/plain", at: [3, 0, 1, 1], tap: how("tap") },
  ];
  const display = await madeUpDisplay({
    screen: {
      format: 1,
      title: "Bar",
      size: { width: 800, height: 400 },
      grid: { columns: 4, rows: 1, gap: 8, pad: 8 },
      theme: "sidegrid/classic",
      pages: [
        { id: "one", title: "One", cards },
        { id: "two", title: "Two", cards: [{ id: "other", widget: "mine/plain", at: [0, 0, 3, 1] }] },
      ],
    },
    widgets: {
      "mine/web": widget({ web: `${origin}/`, keep: true, full: true, zoom: 50, ...more }),
      "mine/plain": widget({ text: "Plain" }),
    },
    known: {},
    more: {
      frames: [origin],
      display: { gestures: { three: { tap: how("three") } } },
      commands: { "made.good": { title: "Good", with: { how: "text" } } },
    },
  });
  const app = { answers, places: [], mice: [], touches: [], again: [] };
  await page.exposeFunction("asApp", (command, { key, ...given }) => {
    expect(key).toBe("key");
    if (command === "site_place") {
      app.places.push(given.sites);
      return given.sites.map(() => app.answers);
    }
    if (command === "site_mouse") {
      app.mice.push(given);
      return "pointer";
    }
    if (command === "site_again") return void app.again.push(given.site);
    app.touches.push(given.touch);
    return command === "touch_frame" ? true : null;
  });
  if (answers) {
    await page.addInitScript(() => {
      window.__TAURI_INTERNALS__ = { invoke: (command, given) => window.asApp(command, given) };
    });
  }
  await page.setViewportSize({ width: 800, height: 400 });
  await page.goto(display.address);
  await expect(page.locator(".web")).toBeVisible();
  const looks = await page.context().newPage();
  return {
    ...{ display, app },
    /** How solid the page is at each of these places, from 0 to 255. */
    async solid(...places) {
      const picture = await page.screenshot({ omitBackground: true });
      return looks.evaluate(
        async ([data, places]) => {
          const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${data}`)).blob());
          const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
          const on = canvas.getContext("2d");
          on.drawImage(bitmap, 0, 0);
          return places.map(([x, y]) => on.getImageData(Math.round(x), Math.round(y), 1, 1).data[3]);
        },
        [picture.toString("base64"), places],
      );
    },
    done: () => display.sent.filter(([path]) => path === "/api/do").map(([, { with: given }]) => given.how),
    async remove() {
      await looks.close();
      await display.remove();
      site.closeAllConnections();
      await new Promise((done) => site.close(done));
    },
  };
}

const isThere = { is: "there", refused: null };
const MIDDLE = [300, 200];
const isOpen = (page) => expect(page.locator(".site[data-open]")).toHaveCount(1);
const isShut = (page) => expect(page.locator(".site[data-open]")).toHaveCount(0);

test("the page is only open where the site is, and what lies over it stays", async ({ page }) => {
  const own = await opened(page, { is: "waits", refused: null });
  try {
    await expect.poll(() => own.app.places.length).toBeGreaterThan(1);
    expect(await own.solid(MIDDLE)).toEqual([255]);
    const { x, y, width, height } = await page.locator(".site").boundingBox();
    expect(own.app.places.at(-1)).toEqual([{ page: "one", card: "web", at: [x, y, x + width, y + height] }]);
    // The page never says which site it is.
    expect(JSON.stringify(own.app.places)).not.toContain("http");
    await expect(page.locator("iframe")).toHaveCount(0);

    own.app.answers = isThere;
    await isOpen(page);
    const grow = await page.locator(".grow").boundingBox();
    const [middle, button, between, other] = await own.solid(
      MIDDLE,
      [grow.x + grow.width / 2, grow.y + grow.height / 2 + 4],
      [x + width + 4, 200],
      [700, 200],
    );
    expect([middle, other, between]).toEqual([0, 255, 255]);
    expect(button).toBeGreaterThan(0);

    own.display.say("alert", { lit: [], show: alert });
    await expect(page.locator("[data-part='alert']")).toBeVisible();
    await page.waitForTimeout(500);
    const over = await page.locator("[data-part='alert']").boundingBox();
    expect((await own.solid([over.x + over.width / 2, over.y + 6]))[0]).toBeGreaterThan(200);
    own.display.say("alert", { lit: [] });
    await expect(page.locator("[data-part='alert']")).toHaveCount(0);

    // It fills the display: closed on the way there, and open again where it is then.
    await page.locator(".grow").click();
    await expect.poll(() => own.app.places.at(-1)[0].at[2]).toBeGreaterThan(780);
    await isOpen(page);
    expect(await own.solid([700, 200])).toEqual([0]);
    // A second tap right after the first belongs to that.
    await page.waitForTimeout(500);
    await page.getByRole("button", { name: "Exit full screen" }).click();
    await expect.poll(() => own.app.places.at(-1)[0].at[2]).toBeLessThan(620);

    own.display.show("two");
    await expect.poll(() => own.app.places.at(-1)).toEqual([]);
    expect(await own.solid(MIDDLE)).toEqual([255]);
    expect(await page.locator("html").getAttribute("data-holes")).toBe(null);
    own.app.answers = { is: "waits", refused: null };
    own.display.show("one");
    await expect.poll(() => own.app.places.at(-1).length).toBe(1);
    await isShut(page);
    expect(await own.solid(MIDDLE)).toEqual([255]);
  } finally {
    await own.remove();
  }
});

test("the mouse and fingers are on the site where it is on top, and Sidegrid's own stay its own", async ({ page }) => {
  const own = await opened(page, isThere);
  const engine = await page.context().newCDPSession(page);
  const touch = (type, ...points) =>
    engine.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y], id) => ({ x, y, id })) });
  const site = { page: "one", card: "web" };
  try {
    await isOpen(page);
    const cursor = () => page.locator(".site").evaluate((node) => getComputedStyle(node).cursor);
    expect(await cursor()).toBe("auto");
    await page.mouse.move(...MIDDLE);
    // The site says a moment later what shape it has there, so it is asked again.
    await expect.poll(() => own.app.mice.map(({ mouse }) => mouse.is)).toEqual(["move", "move", "move"]);
    await expect.poll(cursor).toBe("pointer");
    own.app.mice.length = 0;
    await page.mouse.move(MIDDLE[0] + 1, MIDDLE[1]);
    await page.mouse.move(...MIDDLE);
    await expect.poll(() => own.app.mice.length).toBeGreaterThan(1);
    await page.waitForTimeout(200);
    own.app.mice.length = 0;
    await page.mouse.down();
    await page.mouse.up();
    await page.mouse.wheel(0, 100);
    const heard = () => own.app.mice.map(({ site, mouse }) => [site.card, mouse.is]);
    await expect.poll(heard).toEqual(["down", "up", "wheel"].map((is) => ["web", is]));
    expect(own.app.mice[0]).toMatchObject({ site, mouse: { x: 300, y: 200 } });
    expect(own.app.mice[2].mouse.by).toBeLessThan(0);
    await page.mouse.click(700, 200);
    await expect.poll(own.done).toEqual(["tap"]);
    await expect.poll(() => own.app.mice.at(-1).mouse.is).toBe("leave");
    expect(await cursor()).toBe("auto");

    await touch("touchStart", MIDDLE);
    await touch("touchMove", [300, 150]);
    await touch("touchEnd");
    await expect.poll(() => own.app.touches.map(({ is }) => is).at(-1)).toBe("up");
    expect(own.app.touches[0]).toMatchObject({ is: "down", site, fingers: [{ x: 300, y: 200 }] });
    expect(own.done()).toEqual(["tap"]);

    // Three fingers are the display's.
    own.app.touches.length = 0;
    await touch("touchStart", [200, 200], [300, 200], [400, 200]);
    await touch("touchEnd");
    await expect.poll(own.done).toEqual(["tap", "three"]);
    expect(own.app.touches.at(-1)?.is ?? "cancel").toBe("cancel");

    // What lies over it takes them.
    own.app.touches.length = 0;
    own.app.mice.length = 0;
    own.display.say("power", { brightness: 20, idle: true });
    await expect(page.locator(".veil[data-shut]")).toBeVisible();
    await page.mouse.click(...MIDDLE);
    await touch("touchStart", MIDDLE);
    await touch("touchEnd");
    await page.waitForTimeout(300);
    expect([own.app.touches, own.app.mice.filter(({ mouse }) => mouse.is !== "leave")]).toEqual([[], []]);
  } finally {
    await own.remove();
  }
});

test("where a site can't be kept the card says so", async ({ page, browser }) => {
  const own = await opened(page, { is: "no", refused: null });
  try {
    // As every other web page then, with why.
    await expect(page.locator(".web iframe")).toBeVisible();
    await expect(page.getByText("Allow this site in Edit to show it here.")).toBeVisible();
    // At half its size there is twice as much of it, in the same place.
    const [frame, around] = [page.locator(".web iframe"), page.locator(".framed")];
    const [box, place] = [await frame.boundingBox(), await around.boundingBox()];
    expect(Math.abs(box.width - place.width) + Math.abs(box.height - place.height)).toBeLessThan(1);
    const wide = await page
      .frameLocator(".web iframe")
      .locator("html")
      .evaluate(() => innerWidth);
    expect(Math.abs(wide - 2 * place.width)).toBeLessThan(2);
    expect(await own.solid(MIDDLE)).toEqual([255]);
    own.app.answers = { is: "there", refused: "download" };
    await expect(page.getByText("This page can't save files here.")).toBeVisible();
    await isOpen(page);
    await expect(page.locator(".web iframe")).toHaveCount(0);
    // It is said once, over the site, and goes by itself.
    own.app.answers = { is: "there", refused: "address" };
    await expect(page.getByText("Link not opened.")).toBeVisible();
    own.app.answers = isThere;
    await expect(page.getByText("Link not opened.")).toBeHidden({ timeout: 9000 });
    await isOpen(page);
    own.app.answers = { is: "there", refused: "signin" };
    await expect(page.getByText("To sign in, use Sign in… for this card in Edit.")).toBeVisible();
    own.app.answers = { is: "elsewhere", refused: null };
    await expect(page.getByText("This page goes on at another site.")).toBeVisible();
    await isShut(page);
    own.app.answers = { is: "ended", refused: null };
    await expect(page.getByText("This page stopped.")).toBeVisible();
    await isShut(page);
    await page.getByRole("button", { name: "Load again" }).click();
    await expect.poll(() => own.app.again).toEqual([{ page: "one", card: "web" }]);
    own.app.answers = isThere;
    await isOpen(page);
    await expect(page.getByRole("button", { name: "Load again" })).toHaveCount(0);
  } finally {
    await own.remove();
  }
  const around = await browser.newContext();
  const elsewhere = await around.newPage();
  const other = await opened(elsewhere);
  try {
    await expect(elsewhere.getByText("only shown in a display window of the app")).toBeVisible();
    await expect(elsewhere.locator("iframe")).toHaveCount(0);
  } finally {
    await other.remove();
    await around.close();
  }
});

test("a page that stopped by itself is loaded again by its button, also on a small card and in full screen", async ({
  page,
}) => {
  const own = await opened(page, isThere, { reload: true });
  const button = page.getByRole("button", { name: "Load again" });
  const overlaps = async () => {
    const [a, b] = [await button.boundingBox(), await page.getByRole("button", { name: /full screen/i }).boundingBox()];
    return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
  };
  const middle = async () => {
    const { x, y, width, height } = await button.boundingBox();
    return [x + width / 2, y + height / 2 + 4];
  };
  const spot = { page: "one", card: "web" };
  try {
    await isOpen(page);
    expect(await overlaps()).toBe(false);
    expect((await own.solid(await middle()))[0]).toBeGreaterThan(0);
    own.app.answers = { is: "waits", refused: null };
    await button.click();
    await expect.poll(() => own.app.again).toEqual([spot]);
    await isShut(page);
    own.app.answers = isThere;
    await isOpen(page);
    await page.locator(".grow").click();
    await expect.poll(() => own.app.places.at(-1)[0].at[2]).toBeGreaterThan(780);
    await isOpen(page);
    expect(await overlaps()).toBe(false);
    await page.waitForTimeout(500);
    await button.click();
    await expect.poll(() => own.app.again).toEqual([spot, spot]);
    await page.getByRole("button", { name: "Exit full screen" }).click();
    await page.setViewportSize({ width: 240, height: 120 });
    await isOpen(page);
    expect(await overlaps()).toBe(false);
    // Where nothing draws it any more the button is in the middle, and there is only that one.
    own.app.answers = { is: "ended", refused: null };
    await expect(page.getByText("This page stopped.")).toBeVisible();
    await expect(button).toHaveCount(1);
    // As every other web page it is a frame, which begins at its address again.
    own.app.answers = { is: "no", refused: null };
    await page.setViewportSize({ width: 800, height: 400 });
    const site = page.frameLocator(".web iframe").locator("html");
    await site.evaluate(() => Object.assign(window, { isOld: true }));
    await button.click();
    await expect.poll(() => site.evaluate(() => window.isOld)).toBe(undefined);
  } finally {
    await own.remove();
  }
});
