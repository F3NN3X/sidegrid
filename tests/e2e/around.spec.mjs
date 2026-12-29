import { cpSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { madeUpPc } from "./made-up.mjs";
import { madeUpDisplay } from "./made-up-display.mjs";

const card = (id, widget, at) => ({ id, widget, at });
const number = { format: 1, title: "Mine", icon: "cpu", view: { number: "made.v" } };
const rail = {
  id: "rail",
  edge: "left",
  size: 64,
  rail: [{ pages: true }, { space: true }, { id: "small", widget: "mine/value" }],
};
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 800, height: 300 },
  grid: { columns: 2, rows: 1, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pinned: [rail],
  island: {},
  pages: [
    { id: "one", title: "One", cards: [card("a", "mine/value", [0, 0, 1, 1])] },
    { id: "two", title: "Two", badge: { value: "made.v", above: 5 }, cards: [card("b", "mine/value", [0, 0, 2, 1])] },
  ],
};
const mark = (node) => {
  const all = [...node.querySelectorAll("*")];
  for (const one of all) one.marked = true;
  return all.length;
};
const marked = (node) => [...node.querySelectorAll("*")].filter((one) => one.marked).length;

test("what a lost link leaves on the page stays, says so, and goes on without being drawn anew", async ({ page }) => {
  const display = await madeUpDisplay({
    screen,
    widgets: { "mine/value": number },
    known: { "made.v": {} },
    values: { "made.v": 3 },
  });
  try {
    await page.setViewportSize(screen.size);
    await page.goto(display.address);
    const [stage, keys] = [page.locator(".stage"), page.getByRole("button", { name: "Two" })];
    const value = page.locator('[data-card="a"] .value:not(.room) [data-part="number"]');
    await expect(value).toHaveText("3");
    await expect(page.locator('[data-card="small"] .body[data-fitted]')).toHaveCount(1);
    await expect(keys.locator(".badge")).toBeHidden();
    display.set({ "made.v": 7 });
    await expect(keys.locator(".badge")).toBeVisible();

    // Its time is over while nobody can say so.
    const text = { template: "It is {made.v}.", values: [{ name: "made.v", value: 7 }] };
    const look = { style: "card", at: "t", behind: "nothing", size: "M", seconds: 1 };
    const show = {
      id: "x 1",
      alert: "x",
      title: "High",
      severity: "danger",
      text,
      look,
      since: 0,
      left: 500,
      test: false,
    };
    display.say("alert", { lit: [{ severity: "danger", values: ["made.v"] }], show });
    await expect(page.getByRole("alert")).toContainText("It is 7.");
    await expect(page.locator('[data-card="a"][data-lit="danger"]')).toHaveCount(1);
    display.leave();
    // It is no alert any more as soon as it goes, and is on the page until it is gone.
    await expect(page.locator('[data-part="alert"]')).toHaveCount(0);

    const [all, fits] = [await stage.evaluate(mark), await page.locator(".host").getAttribute("data-fits")];
    const isOld = page.locator('[data-card="a"] [data-old]');
    await expect(page.getByText("Not connected.")).toBeVisible();
    await expect(isOld).toHaveCount(1, { timeout: 15_000 });
    await expect(value).toHaveText("7");
    display.back();
    await expect(isOld).toHaveCount(0, { timeout: 15_000 });
    await expect(page.getByText("Not connected.")).toBeHidden();
    expect(await stage.evaluate(marked)).toBe(all);
    expect(await page.locator(".host").getAttribute("data-fits")).toBe(fits);

    // A key says which page, and the page comes when the server says so. What is pinned is the same as before.
    await keys.click();
    await expect.poll(() => display.sent).toContainEqual(["/api/touch", { page: "two", key: true }]);
    const kept = await page.locator('[data-card="small"]').evaluate(mark);
    display.show("two");
    await expect(page.locator('[data-card="b"] .body[data-fitted]')).toHaveCount(1);
    await expect(keys).toHaveAttribute("aria-current", "page");
    expect(await page.locator('[data-card="small"]').evaluate(marked)).toBe(kept);

    // One of the next screen, which isn't there yet: this one stays where it is.
    display.show("elsewhere");
    display.set({ "made.v": 8 });
    await expect(page.locator('[data-card="b"] .value:not(.room) [data-part="number"]')).toHaveText("8");
    await expect(stage).toHaveAttribute("data-page", "two");
    display.show("two");

    // What is seen is the alert the finger came down on, and not the one that took its place.
    const asks = (id) => ({ from: "alert", id, severity: "danger", text: { template: id, values: [] } });
    const island = page.locator(".island");
    display.say("island", { hidden: false, show: asks("first") });
    await expect(island).toHaveText("first");
    await island.hover();
    await page.mouse.down();
    display.say("island", { hidden: false, show: asks("second") });
    await expect(island).toHaveText("second");
    await page.mouse.up();
    const seen = () => display.sent.filter(([path]) => path === "/api/seen");
    await expect.poll(seen).toEqual([["/api/seen", { id: "first" }]]);

    // Dark because nobody was there: the first touch only wakes it, also when it is lit again while the finger is down.
    const client = await page.context().newCDPSession(page);
    const touch = (type, ...touchPoints) => client.send("Input.dispatchTouchEvent", { type, touchPoints });
    const [veil, first] = [page.locator(".veil[data-shut]"), { x: 32, y: 40 }];
    display.say("power", { brightness: 0, idle: true });
    await expect(veil).toBeVisible();
    const before = display.sent.length;
    const pressed = () => display.sent.slice(before).flatMap(([, { page }]) => page ?? []);
    await touch("touchStart", first);
    await expect.poll(() => display.sent.slice(before)).toEqual([["/api/touch", {}]]);
    display.say("power", { brightness: 100, idle: false });
    await expect(veil).toHaveCount(0);
    // As long as a finger is down: the browser presses nothing for a shorter one that began elsewhere.
    await new Promise((done) => setTimeout(done, 150));
    await touch("touchEnd");
    await touch("touchStart", { x: 32, y: 88 });
    await touch("touchEnd");
    await expect.poll(pressed).toEqual(["two"]);

    // Nobody can say that it is to be lit again.
    display.say("power", { brightness: 0, idle: true });
    await expect(veil).toBeVisible();
    display.leave();
    await expect(page.getByText("Not connected.")).toBeVisible();
    await expect(veil).toHaveCount(0);
    await expect(page.locator(".veil")).toHaveCSS("opacity", "0");
  } finally {
    await display.remove();
  }
});

test("a keyboard reaches nothing under an alert that dims the page, and is where it was after it", async ({ page }) => {
  const widgets = { "mine/value": number };
  const display = await madeUpDisplay({ screen, widgets, known: { "made.v": {} }, values: { "made.v": 3 } });
  try {
    await page.setViewportSize(screen.size);
    await page.goto(display.address);
    const key = page.getByRole("button", { name: "Two" });
    await key.focus();
    const alert = (behind) => {
      const [text, look] = [
        { template: "High", values: [] },
        { style: "card", at: "t", behind, size: "M", seconds: 0 },
      ];
      return { id: `x ${behind}`, alert: "x", title: "High", severity: "danger", text, look, since: 0, test: false };
    };
    const reached = async () => {
      const all = new Set();
      for (let i = 0; i < 6; i++) {
        await page.keyboard.press("Tab");
        all.add(await page.evaluate(() => document.querySelector(".host").shadowRoot.activeElement?.textContent));
      }
      return [...all].filter(Boolean);
    };
    display.say("alert", { lit: [], show: alert("dim") });
    await expect(page.getByRole("alert")).toBeVisible();
    expect(await reached()).toEqual(["Seen"]);
    // Another page comes under it.
    display.show("two");
    await expect(page.locator('[data-card="b"] .body[data-fitted]')).toHaveCount(1);
    await expect(page.locator('[data-card="b"]')).toHaveAttribute("inert", "");
    display.say("alert", { lit: [] });
    await expect(page.locator("[inert]")).toHaveCount(0);
    await expect(key).toBeFocused();
    // One that only lies on the page shuts nothing.
    display.say("alert", { lit: [], show: alert("nothing") });
    await expect(page.getByRole("alert")).toBeVisible();
    expect((await reached()).length).toBeGreaterThan(1);
  } finally {
    await display.remove();
  }
});

const THEMES = "crates/sidegrid-formats/tests/fixtures/packages";

test("a page in another theme is never seen half dressed, and leaves nothing behind", async ({ page }) => {
  test.setTimeout(600_000);
  const pc = await madeUpPc();
  try {
    for (const name of ["anime", "cyberspec"])
      cpSync(join(THEMES, `f3nn3x.${name}/themes/${name}`), join(pc.server.folder, "mine/themes", name), {
        recursive: true,
      });
    await pc.start();
    const cards = (page) => [
      card(`cpu-${page}`, "sidegrid/cpu", [0, 0, 6, 6]),
      card(`history-${page}`, "sidegrid/history", [6, 0, 6, 6]),
    ];
    const desk = {
      ...screen,
      size: { width: 1280, height: 480 },
      grid: { columns: 12, rows: 6 },
      pinned: [{ ...rail, rail: [{ pages: true }] }],
      pages: [
        { id: "one", title: "One", cards: cards("one") },
        { id: "two", title: "Two", theme: "mine/anime", cards: cards("two") },
        { id: "three", title: "Three", theme: "mine/cyberspec", cards: cards("three") },
      ],
    };
    // Slow, so that a page is asked for before its theme is there.
    await page.route("**/api/themes/**", async (route) => {
      await new Promise((done) => setTimeout(done, 150));
      await route.continue();
    });
    await pc.ask("PUT", "api/files/screens/desk", desk, { "if-none-match": "*" });
    await page.setViewportSize(desk.size);
    await page.goto(pc.server.display());
    await pc.letIn(await page.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent(), "Tablet", "mine/desk");
    const shown = (id) => page.locator(`.stage[data-page="${id}"] [data-card="cpu-${id}"] .body[data-fitted]`);
    await expect(shown("one")).toHaveCount(1);

    // Every picture the browser makes: which page it is, and what each part of it wears.
    await page.evaluate(() => {
      window.seen = new Set();
      const stage = document.querySelector(".host").shadowRoot.querySelector(".stage");
      const look = () => {
        const accent = (one) => getComputedStyle(one).getPropertyValue("--own-accent").trim();
        const worn = [".rail", ".island", ".card"].map((part) => [
          ...new Set([...stage.querySelectorAll(part)].map(accent)),
        ]);
        const all = [...stage.querySelectorAll(".card")];
        const isFitted = all.length === 2 && all.every((one) => one.querySelector(".body[data-fitted]"));
        const isLoading = [...document.fonts].some(({ status }) => status !== "loaded");
        const own = all.every((one) => one.dataset.card.endsWith(`-${stage.dataset.page}`));
        window.seen.add(JSON.stringify([stage.dataset.page, ...worn, { isFitted, isLoading, own }]));
        requestAnimationFrame(look);
      };
      requestAnimationFrame(look);
    });
    const open = async (title) => {
      await page.getByRole("button", { name: title, exact: true }).click();
      await expect(shown(title.toLowerCase())).toHaveCount(1);
    };
    for (const title of ["Two", "Three", "One", "Three", "Two", "One"]) await open(title);
    const seen = await page.evaluate(() => [...window.seen]);
    const accents = { one: "#5aa9ff", two: "#c2187e", three: "#ff3b45" };
    const whole = Object.entries(accents).map(([id, accent]) =>
      JSON.stringify([id, [accent], [accent], [accent], { isFitted: true, isLoading: false, own: true }]),
    );
    expect(seen.sort()).toEqual(whole.sort());

    const client = await page.context().newCDPSession(page);
    await client.send("Performance.enable");
    const left = async () => {
      await expect
        .poll(() => page.evaluate(() => document.querySelector(".host").shadowRoot.getAnimations().length))
        .toBe(0);
      await client.send("HeapProfiler.collectGarbage");
      const { metrics } = await client.send("Performance.getMetrics");
      const metric = (name) => metrics.find((one) => one.name === name).value;
      const own = await page.evaluate(() => ({
        sheets: document.querySelector(".host").shadowRoot.adoptedStyleSheets.length,
        canvases: document.querySelector(".host").shadowRoot.querySelectorAll("canvas").length,
        fonts: document.fonts.size,
      }));
      return { ...own, nodes: metric("Nodes"), listeners: metric("JSEventListeners"), workers: page.workers().length };
    };
    const round = async () => {
      for (const title of ["Two", "Three", "One"]) await open(title);
    };
    await round();
    await round();
    // One of the page before is told of as ended a moment later: it isn't part of what there is.
    await expect.poll(() => page.workers().length).toBe(0);
    const before = await left();
    for (let i = 0; i < 25; i++) await round();
    // A worker that was ended is told of a moment later: only what stays was left behind.
    await expect.poll(left, { timeout: 10_000 }).toEqual(before);
  } finally {
    await pc.remove();
  }
});
