// Fingers that Sidegrid reads over USB on a web page in a frame. The app is made up, and does with the browser of the test what the real one
// does with its engine (desktop/src/fingers.rs). Everything here is on this PC.
import { createServer } from "node:http";
import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";
import { listen } from "./server.mjs";

/** It tells our page of each touch that it gets: a sandboxed one may still do that. */
const STRANGER = `<!doctype html><body style="margin:0;height:5000px"><script>
for (const name of ["touchstart", "touchend", "touchcancel", "click", "scroll"])
  addEventListener(name, (event) => parent.postMessage(name === "scroll" ? "scroll" : name + (event.isTrusted ? "" : "?"), "*"));
</script>`;
const TYPES = { down: "touchStart", move: "touchMove", up: "touchEnd", cancel: "touchCancel" };

const how = (how) => ({ do: "made.good", with: { how } });
const text = { template: "Look", values: [] };
const alert = {
  ...{ id: "x 1", alert: "x", title: "High", severity: "danger", text, since: 0, left: 60_000, test: false },
  look: { style: "card", at: "t", behind: "nothing", size: "M" },
};

/** A display with a web page over nearly all of it, and an app around it that answers as `app.answers` says. */
async function opened(page) {
  const site = createServer((_, answer) => answer.writeHead(200, { "content-type": "text/html" }).end(STRANGER));
  await listen(site);
  const origin = `http://127.0.0.1:${site.address().port}`;
  const read = {};
  const widget = (view) => ({ format: 1, title: "Mine", icon: "cpu", view });
  const display = await madeUpDisplay({
    screen: {
      format: 1,
      title: "Bar",
      size: { width: 800, height: 400 },
      grid: { columns: 4, rows: 1, gap: 0, pad: 0 },
      theme: "sidegrid/classic",
      island: { rules: [{ id: "y", title: "Y", tap: how("island") }] },
      pinned: [{ id: "drawer", edge: "left", size: 120, widget: "mine/plain", drawer: true }],
      pages: [
        {
          id: "one",
          title: "One",
          cards: [
            { id: "web", widget: "mine/web", at: [0, 0, 3, 1] },
            { id: "own", widget: "mine/plain", at: [3, 0, 1, 1], tap: how("tap") },
          ],
        },
        { id: "two", title: "Two", cards: [] },
      ],
    },
    widgets: { "mine/web": widget({ web: `${origin}/`, full: true }), "mine/plain": widget({ text: "Plain" }) },
    known: {},
    more: {
      frames: [origin],
      display: { panel: true, gestures: { three: { tap: how("three") } } },
      commands: { "made.good": { title: "Good", with: { how: "text" } } },
    },
    serves: (request, answer) => {
      if (request.url !== "/api/panel") return false;
      answer.writeHead(200, { "content-type": "text/event-stream" });
      read.say = (one) => answer.write(`data: ${JSON.stringify(one)}\n\n`);
      read.say({ state: "connected" });
      return true;
    },
  });

  const app = { calls: [], answers: undefined };
  const engine = await page.context().newCDPSession(page);
  await page.exposeFunction("asApp", async (command, { key, touch }) => {
    app.calls.push([command, key, touch.is]);
    const answer = app.answers?.(touch);
    if (answer) return answer;
    const { is, fingers = [] } = touch;
    const touchPoints = is === "down" ? fingers.slice(-1) : is === "move" ? fingers : [];
    if (TYPES[is]) await engine.send("Input.dispatchTouchEvent", { type: TYPES[is], touchPoints });
    return true;
  });
  await page.addInitScript(() => {
    window.__TAURI_INTERNALS__ = { invoke: (command, given) => window.asApp(command, given) };
    window.heard = [];
    addEventListener("message", ({ data }) => window.heard.push(data));
  });
  await page.setViewportSize({ width: 800, height: 400 });
  await page.goto(display.address);
  await expect(page.locator(".web[data-is='there'] iframe")).toBeVisible();
  await expect.poll(() => read.say !== undefined).toBe(true);
  return {
    ...{ display, app },
    panel: (state) => read.say(state),
    /** Fingers by their numbers, each at a place in px. */
    say(is, places) {
      const ms = Math.round(performance.now());
      const fingers = Object.entries(places).map(([id, [x, y]]) => ({
        id: Number(id),
        is,
        x: x / 800,
        y: y / 400,
        ms,
      }));
      read.say({ fingers, ms });
    },
    still: () => read.say({ fingers: [], ms: Math.round(performance.now()) }),
    /** What the web page has said since this was asked last. */
    heard: () => page.evaluate(() => window.heard.splice(0)),
    done: () => display.sent.filter(([path]) => path === "/api/do").map(([, { with: given }]) => given.how),
    async remove() {
      await display.remove();
      site.closeAllConnections();
      await new Promise((done) => site.close(done));
    },
  };
}

/** Until the web page has heard all of these, in this order. */
const hears = async (own, ...names) => {
  const all = [];
  await expect
    .poll(async () => {
      for (const name of await own.heard()) if (name !== "scroll" || !all.includes(name)) all.push(name);
      return all;
    })
    .toEqual(names);
};
const tap = async (own, at = [300, 200]) => {
  own.say("down", { 1: at });
  own.say("up", { 1: at });
  await hears(own, "touchstart", "touchend", "click");
};

test("a web page is tapped and scrolled, and what Sidegrid needs stays its own", async ({ page }) => {
  const own = await opened(page);
  try {
    await tap(own);
    expect(own.app.calls.every(([command, key]) => command === "touch_frame" && key === "key")).toBe(true);
    // It was a touch of the display too, and pressed nothing on it.
    expect(own.display.sent.some(([path]) => path === "/api/touch")).toBe(true);
    own.say("down", { 1: [300, 300] });
    for (const y of [280, 240, 200, 160, 120]) {
      own.say("move", { 1: [300, y] });
      await page.evaluate(() => new Promise(requestAnimationFrame));
    }
    own.say("up", { 1: [300, 120] });
    own.still();
    await page.waitForTimeout(60);
    own.still();
    await hears(own, "touchstart", "scroll", "touchend");

    // The card beside it, with a finger on the page.
    own.say("down", { 1: [300, 200] });
    own.say("down", { 2: [700, 200] });
    own.say("up", { 2: [700, 200] });
    await expect.poll(own.done).toEqual(["tap"]);
    own.say("up", { 1: [300, 200] });
    await hears(own, "touchstart", "touchend", "click");
  } finally {
    await own.remove();
  }
});

test("three fingers and a swipe from an edge with a drawer are Sidegrid's", async ({ page }) => {
  const own = await opened(page);
  const three = { 1: [200, 200], 2: [300, 200], 3: [400, 200] };
  try {
    own.say("down", three);
    own.say("up", three);
    await expect.poll(own.done).toEqual(["three"]);
    // Nothing on the page was pressed, whatever came of the first two.
    expect(await own.heard()).not.toContain("click");
    own.app.calls.length = 0;
    own.say("down", { 1: [10, 200] });
    for (const x of [60, 120, 200]) own.say("move", { 1: [x, 200] });
    own.say("up", { 1: [200, 200] });
    await page.waitForTimeout(60);
    own.still();
    await expect(page.locator('[data-card="drawer"]')).toBeVisible();
    expect(own.app.calls).toEqual([]);
  } finally {
    await own.remove();
  }
});

test("whatever comes between a finger and a web page has it let go, and the next one works", async ({ page }) => {
  const own = await opened(page);
  const { display } = own;
  const turn = (isHidden) =>
    page.evaluate((isHidden) => {
      Object.defineProperty(document, "hidden", { configurable: true, get: () => isHidden });
      document.dispatchEvent(new Event("visibilitychange"));
    }, isHidden);
  // It is there all the time, and is wider with what it says. While it can't be touched, a finger goes through it to the page.
  const show = { from: "rule", id: "y", text: { ...text, template: "Something that takes much room" }, since: 0 };
  const ways = {
    alert: [() => display.say("alert", { lit: [], show: alert }), () => display.say("alert", { lit: [] })],
    island: [
      async () => {
        display.say("island", { hidden: false, show: { ...show, id: "none" } });
        await expect(page.locator(".island")).toContainText(show.text.template);
        await page.waitForTimeout(400);
        expect(await own.heard()).toEqual([]);
        display.say("island", { hidden: false, show });
      },
      () => display.say("island", { hidden: false }),
    ],
    dim: [
      () => display.say("power", { brightness: 20, idle: true }),
      () => display.say("power", { brightness: 100, idle: false }),
    ],
    "full screen": [
      () => page.locator(".grow").click(),
      () => page.getByRole("button", { name: "Exit full screen" }).click(),
    ],
    unplugged: [() => own.panel({ state: "missing" }), () => own.panel({ state: "connected" })],
  };
  // With these the frame goes too, so the app is all that hears of it.
  const ends = {
    hidden: [() => turn(true), () => turn(false)],
    "another page": [() => display.show("two"), () => display.show("one")],
  };
  const isThere = () => expect(page.locator(".web[data-is='there'] iframe")).toBeVisible();
  try {
    for (const [name, [comes, goes]] of Object.entries(ways)) {
      await test.step(name, async () => {
        own.say("down", { 1: [300, 200] });
        await hears(own, "touchstart");
        await comes();
        await hears(own, "touchcancel");
        own.say("up", { 1: [300, 200] });
        await goes();
        // What was over it is gone again, also its way out.
        await expect(page.locator(".veil[data-shut], [data-part='alert']")).toHaveCount(0);
        await page.waitForTimeout(700);
        await tap(own);
      });
    }
    for (const [name, [goes, comes]] of Object.entries(ends)) {
      await test.step(name, async () => {
        own.say("down", { 1: [300, 200] });
        await hears(own, "touchstart");
        own.app.calls.length = 0;
        await goes();
        await expect.poll(() => own.app.calls.map(([, , is]) => is)).toContain("cancel");
        await comes();
        await isThere();
        await page.waitForTimeout(700);
        await tap(own);
      });
    }
  } finally {
    await own.remove();
  }
});

test("an app that doesn't answer costs one touch, and one whose engine says no is said", async ({ page }) => {
  const own = await opened(page);
  try {
    own.app.answers = ({ is }) => is === "down" && new Promise(() => {});
    own.say("down", { 1: [300, 200] });
    await expect.poll(() => own.app.calls.map(([, , is]) => is)).toEqual(["down", "cancel"]);
    own.app.answers = undefined;
    await tap(own);
    own.app.answers = () => Promise.reject(new Error("refused"));
    const says = page.getByText("Web pages don't respond to touch on this display.");
    for (let i = 0; i < 3; i++) {
      await expect(says).toBeHidden();
      const count = own.app.calls.length;
      own.say("down", { 1: [300, 200] });
      own.say("up", { 1: [300, 200] });
      await expect.poll(() => own.app.calls.length).toBeGreaterThan(count + 1);
    }
    await expect(says).toBeVisible();
    // From here on it is as without the app, and the rest of the display works.
    const count = own.app.calls.length;
    own.say("down", { 1: [300, 200] });
    own.say("up", { 1: [300, 200] });
    own.say("down", { 1: [700, 200] });
    own.say("up", { 1: [700, 200] });
    await expect.poll(own.done).toEqual(["tap"]);
    expect(own.app.calls).toHaveLength(count);
  } finally {
    await own.remove();
  }
});
