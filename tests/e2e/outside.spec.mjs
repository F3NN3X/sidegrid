// What a stranger's page in a frame can't do, and what plays of what a value names. Everything here is on this PC.
import { readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";
import { listen, ownServer } from "./server.mjs";

/** Tries all that it may not, and tells its own server what came of it: the only one it can tell. */
const STRANGER = `<!doctype html><title>Stranger</title><body><p>Hello from outside</p><script>
const said = {};
const attempt = (name, run) => { try { said[name] = String(run()); } catch (error) { said[name] = error.name; } };
const ours = new URLSearchParams(location.search).get("ours");
attempt("parent", () => parent.document.title);
attempt("frame", () => frameElement);
attempt("storage", () => localStorage.length);
attempt("cookie", () => document.cookie);
attempt("window", () => open("/other"));
attempt("top", () => { top.location.href = "/moved"; });
attempt("dialog", () => confirm("?"));
attempt("camera", () => document.featurePolicy?.allowsFeature("camera"));
attempt("place", () => document.featurePolicy?.allowsFeature("geolocation"));
const save = Object.assign(document.createElement("a"), { href: "/file", download: "file.txt" });
document.body.append(save);
save.click();
const reached = fetch(ours + "api/status").then(() => "yes", () => "no");
reached.then((is) => {
  said.reached = is;
  new Image().src = "/said?" + new URLSearchParams(said);
  setInterval(() => { new Image().src = "/still?" + Math.random(); }, 100);
});
</script>`;

/** A web server that only remembers what it was asked. */
async function stranger() {
  const asked = [];
  const server = createServer((request, answer) => {
    asked.push(request);
    const { pathname } = new URL(request.url, "http://made.up");
    if (pathname === "/away")
      return answer.writeHead(302, { location: new URLSearchParams(request.url.split("?")[1]).get("to") }).end();
    if (pathname === "/file")
      return answer.writeHead(200, { "content-disposition": "attachment; filename=file.txt" }).end("ok");
    answer.writeHead(200, { "content-type": "text/html", "set-cookie": "seen=before; path=/" });
    return answer.end(pathname === "/page" ? STRANGER : "ok");
  });
  await listen(server);
  const of = (path) => asked.filter(({ url }) => url.startsWith(path));
  return {
    origin: `http://127.0.0.1:${server.address().port}`,
    of,
    remove() {
      server.closeAllConnections();
      return new Promise((done) => server.close(done));
    },
  };
}

/** Saves this screen and pairs a display that shows it. Its key. */
async function pairs(page, ours, token, screen) {
  const ask = async (method, path, data, as = token) => {
    const headers = { Authorization: `Bearer ${as}`, "If-None-Match": "*" };
    const answer = await page.request.fetch(new URL(path, ours).href, { method, headers, data });
    expect(answer.ok(), `${path}: ${await answer.text()}`).toBe(true);
    return answer.json();
  };
  await ask("PUT", "/api/files/screens/desk", screen);
  const { code, secret } = await ask("POST", "/api/pair");
  await ask("POST", "/api/displays/pair", { code, title: "Desk", screen: "mine/desk" });
  return (await ask("GET", "/api/pair", undefined, secret)).key;
}

test("a page in a frame can't reach the page around it, open a window or move it", async ({ page, context }) => {
  test.setTimeout(600_000);
  const [listed, other] = [await stranger(), await stranger()];
  const server = ownServer("clock");
  try {
    writeFileSync(
      join(server.folder, "state/settings.json"),
      JSON.stringify({ format: 1, network: { pages: [listed.origin] } }),
    );
    const token = await server.start();
    const ours = server.display();
    const web = (id, x, url) => ({ id, widget: "sidegrid/web-page", at: [x, 0, 1, 2], settings: { url } });
    const cards = [
      web("listed", 0, `${listed.origin}/page?ours=${encodeURIComponent(ours)}`),
      web("other", 1, `${other.origin}/page`),
      web("own", 2, ours),
      web("away", 3, `${listed.origin}/away?to=${encodeURIComponent(ours)}`),
    ];
    const screen = {
      format: 1,
      title: "Desk",
      size: { width: 1200, height: 480 },
      grid: { columns: 4, rows: 2 },
      theme: "sidegrid/classic",
      pages: [
        { id: "one", title: "First", cards },
        { id: "two", title: "Second", cards: [] },
      ],
      pinned: [{ id: "rail", edge: "left", size: 64, rail: [{ pages: true }] }],
    };
    const key = await pairs(page, ours, token, screen);

    const events = [];
    page.on("dialog", (dialog) => events.push("dialog") && dialog.dismiss());
    page.on("download", () => events.push("download"));
    context.on("page", () => events.push("window"));
    const seen = `${ours}#${key}`;
    await page.goto(seen);
    const inFrame = page.frameLocator('[data-card="listed"] iframe');
    await expect(inFrame.getByText("Hello from outside")).toBeVisible();
    await expect.poll(() => listed.of("/still").length).toBeGreaterThan(2);
    const said = Object.fromEntries(new URL(listed.of("/said")[0].url, listed.origin).searchParams);
    expect(said).toEqual({
      parent: "SecurityError",
      frame: "null",
      storage: "SecurityError",
      cookie: "SecurityError",
      window: "null",
      top: "SecurityError",
      dialog: "false",
      camera: "false",
      place: "false",
      reached: "no",
    });
    expect(events).toEqual([]);
    expect(page.url()).toBe(seen);
    expect(listed.of("/other").length + listed.of("/moved").length).toBe(0);
    // One that nobody listed, our own, and one that leads there.
    const card = (id) => page.locator(`[data-card="${id}"]`);
    await expect(card("other")).toContainText("Use HTTPS or allow the local address");
    await expect(card("own")).toContainText("doesn't show its own pages");
    await expect.poll(() => listed.of("/away").length).toBe(1);
    expect(page.frames().filter((frame) => frame.url().startsWith(ours)).length).toBe(1);
    expect(other.of("/").length).toBe(0);

    // Nobody sees it, so it doesn't run.
    await page.getByRole("button", { name: "Second" }).click();
    await expect(page.locator("iframe")).toHaveCount(0);
    const before = listed.of("/still").length;
    await page.getByRole("button", { name: "First" }).click();
    await expect(inFrame.getByText("Hello from outside")).toBeVisible();
    expect(listed.of("/page").length).toBe(2);
    expect(listed.of("/still").length - before).toBeLessThan(10);

    // It isn't told where it is shown, and what it left here is gone when our own page is loaded again.
    await page.reload();
    await expect.poll(() => listed.of("/page").length).toBe(3);
    expect(listed.of("/page").map(({ headers }) => headers.referer)).toEqual([undefined, undefined, undefined]);
    expect(listed.of("/page")[2].headers.cookie).toBeUndefined();
  } finally {
    await server.remove();
    await Promise.all([listed.remove(), other.remove()]);
  }
});

test("a video of YouTube has its own origin, and reaches no more than any other page", async ({ page, context }) => {
  test.setTimeout(600_000);
  const server = ownServer("clock");
  const ID = "aB3_-xyZ019";
  const HOST = "https://www.youtube-nocookie.com";
  try {
    const token = await server.start();
    const ours = server.display();
    const web = (id, x, url) => ({ id, widget: "sidegrid/web-page", at: [x, 0, 1, 1], settings: { url } });
    const key = await pairs(page, ours, token, {
      format: 1,
      title: "Desk",
      size: { width: 1200, height: 480 },
      grid: { columns: 2, rows: 1 },
      theme: "sidegrid/classic",
      pages: [{ id: "one", title: "First", cards: [web("video", 0, `https://youtu.be/${ID}`), web("page", 1, HOST)] }],
    });
    // Nothing here is really asked: what YouTube would send is a page that tries all it may not.
    const asked = [];
    await context.route(/^https:/, (route) => {
      const request = route.request();
      asked.push({ url: request.url(), referer: request.headers().referer });
      const isVideo = request.url() === `${HOST}/embed/${ID}`;
      // The browser can ask first whether a site may reach this PC. Nobody says yes, so it waits: that is no answer either.
      const wait = `Promise.race([reached, new Promise((done) => setTimeout(done, 3000, "no"))])`;
      const tries = STRANGER.replace('get("ours")', `get("ours") ?? ${JSON.stringify(ours)}`);
      const body = isVideo ? tries.replace("reached.then((is)", `${wait}.then((is)`) : "ok";
      return route.fulfill({ contentType: "text/html", body });
    });
    const events = [];
    page.on("dialog", (dialog) => events.push("dialog") && dialog.dismiss());
    page.on("download", () => events.push("download"));
    context.on("page", () => events.push("window"));
    await page.goto(`${ours}#${key}`);
    const said = () => asked.find(({ url }) => url.startsWith(`${HOST}/said`));
    await expect.poll(said).toBeTruthy();
    expect(Object.fromEntries(new URL(said().url).searchParams)).toEqual({
      parent: "SecurityError",
      frame: "null",
      storage: "0",
      cookie: "",
      window: "null",
      top: "SecurityError",
      dialog: "false",
      camera: "false",
      place: "false",
      reached: "no",
    });
    expect(events).toEqual([]);
    // It hears who shows it, and not which address that is. Any other page of the same site has the closed frame, and hears nothing.
    const first = (url) => asked.find((one) => one.url === url);
    expect(first(`${HOST}/embed/${ID}`).referer).toBe(new URL("/", ours).href);
    expect(first(`${HOST}/`).referer).toBeUndefined();
    const rules = (id) =>
      page.locator(`[data-card="${id}"] iframe`).evaluate((frame) => [frame.sandbox.value, frame.allow]);
    expect(await rules("video")).toEqual(["allow-scripts allow-forms allow-same-origin", "fullscreen"]);
    expect(await rules("page")).toEqual(["allow-scripts allow-forms", ""]);

    // What it may do isn't for a page it goes on to.
    const video = page.frames().find((frame) => frame.url().endsWith(ID));
    await video.evaluate(() => location.assign("https://example.com/next")).catch(() => {});
    await expect(page.locator('[data-card="video"]')).toContainText("Video closed after redirecting");
    await expect(page.locator('[data-card="video"] iframe')).toHaveCount(0);
  } finally {
    await server.remove();
  }
});

/** A tap that comes sooner after another one belongs to that. */
const later = (page) => page.waitForTimeout(600);

test("a card fills the display and goes back, and the page on it is loaded once", async ({ page }) => {
  test.setTimeout(600_000);
  const site = await stranger();
  const web = JSON.parse(readFileSync("builtin/widgets/web-page/widget.json", "utf8"));
  const plain = { format: 1, title: "Plain", settings: [], view: { col: [{ text: "Plain" }] } };
  const url = `${site.origin}/page?ours=${encodeURIComponent("http://127.0.0.1:9/")}`;
  const card = (id, widget, x, more) => ({ id, widget, at: [x, 0, 1, 1], ...more });
  const cards = [
    card("site", "sidegrid/web-page", 0, { settings: { url, full: true, stays: 1 } }),
    // As one from before has it.
    card("old", "sidegrid/web-page", 1, { settings: { url: `${site.origin}/old` } }),
    card("other", "mine/plain", 2, { tap: { full: 0 } }),
  ];
  const display = await madeUpDisplay({
    screen: {
      format: 1,
      title: "Desk",
      size: { width: 1200, height: 480 },
      grid: { columns: 3, rows: 1 },
      theme: "sidegrid/classic",
      island: { edge: "top" },
      pages: [
        { id: "one", title: "One", cards },
        { id: "two", title: "Two", cards: [card("site", "mine/plain", 0)] },
      ],
    },
    widgets: { "sidegrid/web-page": web, "mine/plain": plain },
    known: {},
    values: {},
    more: { frames: [site.origin] },
  });
  try {
    await page.setViewportSize({ width: 1200, height: 480 });
    await page.goto(display.address);
    const at = (id) => page.locator(`[data-card="${id}"]`);
    const wide = page.locator(".card[data-wide]");
    const back = page.getByRole("button", { name: "Exit full screen" });
    const grow = page.getByRole("button", { name: "Full screen", exact: true });
    await expect(page.frameLocator('[data-card="site"] iframe').getByText("Hello from outside")).toBeVisible();
    await expect(page.frameLocator('[data-card="old"] iframe').getByText("ok")).toBeVisible();
    await expect(grow).toHaveCount(1);
    const small = await at("site").boundingBox();
    const fills = async (id) => {
      await expect(wide).toHaveAttribute("data-card", id);
      expect(await wide.boundingBox()).toEqual({ x: 0, y: 0, width: 1200, height: 480 });
      await expect(back).toBeVisible();
    };

    // The button on it, the way back, and Escape, also after a touch elsewhere on the card.
    await grow.click();
    await fills("site");
    await expect(at("other")).toBeHidden();
    await later(page);
    await back.click();
    await expect(wide).toHaveCount(0);
    expect(await at("site").boundingBox()).toEqual(small);
    await later(page);
    await at("other").click();
    await fills("other");
    await page.evaluate(() => document.querySelector(".host").shadowRoot.activeElement?.blur());
    await page.keyboard.press("Escape");
    await expect(wide).toHaveCount(0);

    // An alert lies over it, and a display that dims, another page and another screen end it.
    await grow.click();
    await fills("site");
    const text = { template: "Too hot", values: [] };
    const show = { id: "1", alert: "hot", title: "Hot", severity: "danger", text, since: 0, look: { style: "banner" } };
    display.say("alert", { show });
    await expect(page.getByText("Too hot").first()).toBeVisible();
    await expect(wide).toHaveCount(1);
    display.say("alert", {});
    display.say("power", { brightness: 20, idle: true });
    await expect(wide).toHaveCount(0);
    display.say("power", { brightness: 100, idle: false });
    await grow.click();
    await fills("site");
    expect([site.of("/page").length, site.of("/old").length]).toEqual([1, 1]);
    display.show("two");
    await expect(at("site")).toContainText("Plain");
    await expect(wide).toHaveCount(0);
    display.show("one");
    await expect(grow).toBeVisible();
    await expect(wide).toHaveCount(0);
    await expect.poll(() => site.of("/page").length).toBe(2);
    await at("other").click();
    await fills("other");
    await later(page);
    display.put({ name: "mine/next" });
    await expect(wide).toHaveCount(0);

    // By itself, after the time that was set.
    await page.clock.install();
    await grow.click();
    await fills("site");
    await page.clock.runFor(55_000);
    await expect(wide).toHaveCount(1);
    await page.clock.runFor(6_000);
    await expect(wide).toHaveCount(0);
    expect(site.of("/page").length).toBe(2);
    expect(site.of("/old").length).toBe(2);
  } finally {
    await display.remove();
    await site.remove();
  }
});

test("a card that fills the display keeps its drawer and its arrangement, and a double tap opens it", async ({
  page,
}) => {
  test.setTimeout(600_000);
  const site = await stranger();
  const shows = (path) => ({ web: `${site.origin}/${path}`, full: true, grow: 1 });
  const picks = {
    ...{ format: 1, title: "Picks", settings: [], view: { col: [{ text: "Large" }, shows("large")] } },
    ...{ layouts: { small: shows("small") }, pick: [{ below: { width: 700 }, use: "small" }] },
  };
  const item = (id, more) => ({ id, mode: "float", size: 300, ...more });
  const widget = "mine/picks";
  const display = await madeUpDisplay({
    screen: {
      ...{ format: 1, title: "Desk", size: { width: 1200, height: 480 }, grid: { columns: 2, rows: 1 } },
      theme: "sidegrid/classic",
      pinned: [
        item("drawn", { widget, edge: "left", drawer: true }),
        item("rail", { edge: "bottom", mode: "room", size: 160, rail: [{ id: "railed", widget }] }),
      ],
      pages: [{ id: "one", title: "One", cards: [{ id: "right", widget, at: [1, 0, 1, 1] }] }],
    },
    widgets: { [widget]: picks },
    known: {},
    values: {},
    more: { frames: [site.origin] },
  });
  try {
    await page.setViewportSize({ width: 1200, height: 480 });
    await page.clock.install();
    await page.goto(display.address);
    const at = (id) => page.locator(`[data-card="${id}"]`);
    const wide = page.locator(".card[data-wide]");
    const back = page.getByRole("button", { name: "Exit full screen" });
    const grow = (id) => at(id).getByRole("button", { name: "Full screen", exact: true });
    await expect(at("railed").locator("iframe")).toBeVisible();
    await expect(grow("railed")).toHaveCount(0);
    await expect(at("right").locator("iframe")).toBeVisible();

    // The card reaches the corner where the way back is then.
    await grow("right").dblclick();
    await expect(wide).toHaveAttribute("data-card", "right");
    await later(page);
    await expect(wide).toHaveCount(1);
    await back.click();
    await expect(wide).toHaveCount(0);
    await later(page);

    await page.mouse.move(4, 150);
    await page.mouse.down();
    await page.mouse.move(300, 150, { steps: 4 });
    await page.mouse.up();
    await expect(at("drawn").locator("iframe")).toBeVisible();
    await grow("drawn").click();
    await expect(wide).toHaveAttribute("data-card", "drawn");
    await page.clock.runFor(60_000);
    await expect(wide).toHaveAttribute("data-card", "drawn");
    // The drawer has its whole time again after that.
    await page.keyboard.press("Escape");
    await expect(wide).toHaveCount(0);
    await page.clock.runFor(6_000);
    await expect(at("drawn")).toBeVisible();
    await page.clock.runFor(3_000);
    await expect(at("drawn")).toHaveCount(0);
    expect([site.of("/small").length, site.of("/large").length]).toEqual([3, 0]);
  } finally {
    await display.remove();
    await site.remove();
  }
});

test("a tap that opens a page and then full screen has a pinned card fill the display there, and no other", async ({
  page,
}) => {
  let shows;
  const both = [{ page: "two" }, { full: 0 }];
  const card = (id, at, tap) => ({ id, widget: "mine/plain", at, ...(tap && { tap }) });
  const display = await madeUpDisplay({
    screen: {
      format: 1,
      title: "Wide",
      size: { width: 1200, height: 480 },
      grid: { columns: 2, rows: 1, gap: 8, pad: 8 },
      theme: "sidegrid/classic",
      pinned: [{ id: "stays", edge: "left", size: 200, widget: "mine/plain", tap: both }],
      pages: [
        { id: "one", title: "One", cards: [card("same", [0, 0, 1, 1], both)] },
        { id: "two", title: "Two", cards: [card("same", [1, 0, 1, 1])] },
      ],
    },
    widgets: { "mine/plain": { format: 1, title: "Plain", icon: "cpu", view: { text: "Plain" } } },
    known: {},
    values: {},
    said: (path, { page }) => {
      if (path === "/api/touch" && page) shows(page);
      return [200];
    },
  });
  try {
    await page.setViewportSize({ width: 1200, height: 480 });
    await page.goto(display.address);
    const at = (id) => page.locator(`[data-card="${id}"]`);
    const wide = page.locator(".card[data-wide]");
    // The page comes before the answer to the touch, or a while after it.
    for (const wait of [undefined, 400]) {
      shows = (to) => (wait ? setTimeout(display.show, wait, to) : display.show(to));
      await expect(page.locator('.stage[data-page="one"]')).toHaveCount(1);
      await at("stays").click();
      await expect(page.locator('.stage[data-page="two"]')).toHaveCount(1);
      await expect(wide).toHaveAttribute("data-card", "stays");
      await later(page);
      await expect(wide).toHaveCount(1);
      display.show("one");
      await expect(wide).toHaveCount(0);
      // The one that is called the same on the other page is another card.
      await at("same").click();
      await expect(page.getByText("This card isn't on the page that is open now.").first()).toBeVisible();
      await expect(page.locator('.stage[data-page="two"]')).toHaveCount(1);
      await expect(wide).toHaveCount(0);
      display.show("one");
    }
  } finally {
    await display.remove();
  }
});

const CLIP = "a".repeat(32);
const CAMERA = "b".repeat(32);

/** A clip of a second, 16 by 16 px, WebM with VP8. Made by a browser once: one that is made in the test is empty on a slow machine. */
const SECOND = Buffer.from(
  [
    "GkXfo59ChoEBQveBAULygQRC84EIQoKEd2VibUKHgQRChYECGFOAZwEAAAAAAAPqEU2bdLlNu4tTq4QVSalmU6yBbk27i1OrhBZUrmtTrIGTTbuLU6uEH0O2",
    "dVOsgdRNu4xTq4QcU7trU6yCA9jsrgAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAVSalmoCrXsYMPQkBEiYREdgZmTYCG",
    "Q2hyb21lV0GGQ2hyb21lFlSua7yuuteBAXPFh1stTT5KDX6DgQFV7oEBhoVWX1ZQOOCdsIEQuoEQU8CBAVWwkFWxgQFVuYECVbqBDVW7gQEfQ7Z1AQAAAAAA",
    "AvjngQCg4KG1gQAAALACAJ0BKhAAEAAABwiFhYiZhIgBJBATrVAfwBBn7iD+7a/f/kFywuuRr/xu3GG+9AB1oaampO6BAaWfEAIAnQEqEAAQAAGHCIWFiJmE",
    "iAgCAAwNYAD+/k3gAKDHoaeBAHIA8QEAABAUABgHT/gz//MNAAAA/v42Jf1dqHRpBP8W4dwAngB1oZimlu6BAaWRsQEABhBcABgAGFgv9AAIAAD7gQCgyKGo",
    "gQDeAPEBAAAQCSAAwDpAQZ//mGgGsP7tr9/+QXLC65Gv/G7cYb70AHWhmKaW7oEBpZGxAQAGEFQAGAAYWC/0AAgAAPuBcqDGoaaBAUsAsQEAABAJIADAAYH/",
    "oGAAAP7+lIB/43bjDfgu/8guWF1xGHWhmKaW7oEBpZGxAQAGEEwAGAAYWC/0AAgAAPuB3qDHoaaBAbcAsQEAABAJIADAAYH/oGAGEP7tr9/+QXLC65Gv/G7c",
    "Yb70AHWhmKaW7oEBpZGxAQAGEDQAGAAYWC/0AAgAAPuCAUugx6GmgQIlALEBAAAQCSAAwAGB/6BgAAD+/pSAf+N24w34Lv/ILlhdcRh1oZimlu6BAaWRsQEA",
    "BhAsABgAGFgv9AAIAAD7ggG3oMehpoECkgCxAQAAEAkgAMABgf+gYAYQ/u2v3/5BcsLrka/8btxhvvQAdaGYppbugQGlkbEBAAYQJAAYABhYL/QACAAA+4IC",
    "JaDHoaaBAv8A0QEAABAQFGAdP+DP/8w0AAD+/pSAf3ByTpeOH/cfAeqvEHWhmKaW7oEBpZGxAQAGECwUYABhYL/QACAAAPuCApKgyaGogQNrAPEBAAAQCSAA",
    "wDpAQZ//mGgGsP7tr9/+QXLC65Gv/G7cYb70AHWhmKaW7oEBpZGxAQAGECAAGAAYWC/0AAgAAPuCAv+gx6GmgQPYALEBAAAQCSAAwAGB/6BgAAD+/pSAf+N2",
    "4w34Lv/ILlhdcRh1oZimlu6BAaWRsQEABhAYABgAGFgv9AAIAAD7ggNrHFO7a427i7OBALeG94EB8YHU",
  ].join(""),
  "base64",
);

/** A picture, made by the browser. */
const made = async (page) =>
  Buffer.from(
    await page.evaluate(() => {
      const canvas = Object.assign(document.createElement("canvas"), { width: 64, height: 48 });
      canvas.getContext("2d").fillRect(0, 0, 64, 48);
      return canvas.toDataURL("image/jpeg").split(",")[1];
    }),
    "base64",
  );

/** Whether this browser plays the clip at all, or what it says. */
const plays = (page) =>
  page.evaluate(async (clip) => {
    const video = Object.assign(document.createElement("video"), {
      muted: true,
      src: `data:video/webm;base64,${clip}`,
    });
    return video.play().then(() => "plays", String);
  }, SECOND.toString("base64"));

test("a clip and a camera play with a ticket while they are seen, and one that isn't there says so", async ({
  page,
}) => {
  expect(await plays(page)).toBe("plays");
  const jpeg = await made(page);
  const open = new Set();
  const asked = [];
  let last = 0;
  const tickets = new Map();
  const serves = (request, answer) => {
    if (request.url === "/api/stream" && request.method === "POST") {
      let body = "";
      request.on("data", (part) => {
        body += part;
      });
      request.on("end", () => {
        const ticket = String(++last);
        tickets.set(ticket, JSON.parse(body).picture);
        answer.writeHead(201, { "content-type": "application/json" });
        answer.end(JSON.stringify({ address: `/api/stream/${ticket}` }));
      });
      return true;
    }
    const [, ticket] = /^\/api\/stream\/(\d+)$/.exec(request.url) ?? [];
    if (!ticket) return false;
    const what = tickets.get(ticket);
    asked.push([what, request.headers.authorization]);
    if (what === CLIP) {
      answer.writeHead(200, { "content-type": "video/webm" });
      answer.end(SECOND);
      return true;
    }
    answer.writeHead(200, { "content-type": "multipart/x-mixed-replace; boundary=b" });
    const frame = () => {
      answer.write(`--b\r\nContent-Type: image/jpeg\r\nContent-Length: ${jpeg.length}\r\n\r\n`);
      answer.write(jpeg);
      answer.write("\r\n");
    };
    frame();
    const timer = setInterval(frame, 50);
    open.add(answer);
    answer.on("close", () => {
      clearInterval(timer);
      open.delete(answer);
    });
    return true;
  };
  const widget = (video, rest) => ({
    format: 1,
    title: "V",
    about: "For a test.",
    icon: "video",
    view: { video, grow: 1, ...rest },
  });
  const names = ["clip", "camera", "nothing"];
  const cards = names.map((id, x) => ({
    ...{ id, widget: `mine/${id}`, at: [x, 0, 1, 1] },
    ...(id !== "camera" && { tap: { full: 0 } }),
  }));
  const server = await madeUpDisplay({
    screen: {
      format: 1,
      title: "T",
      size: { width: 900, height: 300 },
      grid: { columns: 3, rows: 1 },
      theme: "sidegrid/classic",
      pages: [
        { id: "one", title: "One", cards },
        { id: "two", title: "Two", cards: [] },
      ],
    },
    widgets: Object.fromEntries(names.map((id) => [`mine/${id}`, widget(`t.${id}`, { sound: id === "clip" })])),
    known: Object.fromEntries(names.map((id) => [`t.${id}`, { type: "video" }])),
    values: { "t.clip": `/api/plugin-picture/${CLIP}`, "t.camera": `/api/plugin-picture/${CAMERA}`, "t.nothing": null },
    serves,
  });
  try {
    await page.goto(server.address);
    const player = page.locator('[data-card="clip"] video[data-there]');
    await expect(player).toBeVisible();
    await expect.poll(() => player.evaluate((node) => node.currentTime)).toBeGreaterThan(0);
    expect(await player.evaluate((node) => node.muted)).toBe(true);
    await page.getByLabel("Sound").click();
    expect(await player.evaluate((node) => node.muted)).toBe(false);
    // That was all it did.
    await expect(page.locator("[data-wide]")).toHaveCount(0);
    await expect(page.locator('[data-card="camera"] img.plays[data-there]')).toBeVisible();
    await expect(page.locator('[data-card="nothing"]')).toContainText("No content available");
    expect(open.size).toBe(1);
    expect(asked.every(([, key]) => key === undefined)).toBe(true);

    // What another card covers has no connection.
    await page.locator('[data-card="nothing"]').click();
    await expect(page.locator('[data-card="nothing"][data-wide]')).toHaveCount(1);
    await expect.poll(() => open.size).toBe(0);
    await page.keyboard.press("Escape");
    await expect.poll(() => open.size).toBe(1);
    await expect(player).toBeVisible();
    expect(await player.evaluate((node) => node.muted)).toBe(true);
    await expect(page.getByLabel("Sound")).toHaveAttribute("aria-pressed", "false");

    server.show("two");
    await expect.poll(() => open.size).toBe(0);
    server.show("one");
    await expect.poll(() => open.size).toBe(1);
    server.say("power", { brightness: 0, idle: true });
    await expect.poll(() => open.size).toBe(0);
    await expect(page.locator("video, img.plays")).toHaveCount(0);
  } finally {
    await server.remove();
  }
});

test("a picture that wasn't there comes by itself, and stays when its server is gone", async ({ page }) => {
  // It goes an hour on, and between 4 and 6 at night a display loads itself again.
  await page.clock.install({ time: new Date(2026, 5, 1, 12) });
  const jpeg = await made(page);
  let [isThere, asked] = [false, 0];
  const serves = (request, answer) => {
    if (!request.url.startsWith("/api/outside-picture?")) return false;
    asked++;
    answer.writeHead(isThere ? 200 : 502, { "content-type": isThere ? "image/jpeg" : "application/json" });
    answer.end(isThere ? jpeg : "{}");
    return true;
  };
  const server = await madeUpDisplay({
    screen: {
      format: 1,
      title: "T",
      size: { width: 300, height: 300 },
      grid: { columns: 1, rows: 1 },
      theme: "sidegrid/classic",
      pages: [{ id: "one", title: "One", cards: [{ id: "a", widget: "mine/a", at: [0, 0, 1, 1] }] }],
    },
    widgets: {
      "mine/a": {
        format: 1,
        title: "A",
        icon: "picture",
        settings: [{ id: "one", title: "One", type: "picture", default: "https://a.example.com/a.jpg" }],
        view: { image: "set.one", grow: 1 },
      },
    },
    known: {},
    values: {},
    serves,
  });
  try {
    await page.goto(server.address);
    const picture = page.locator('[data-card="a"] img[src^="blob:"]');
    await expect.poll(() => asked).toBe(1);
    await expect(picture).toHaveCount(0);
    isThere = true;
    await page.clock.fastForward(61_000);
    await expect(picture).toHaveCount(1);
    expect(asked).toBe(2);
    isThere = false;
    await page.clock.fastForward(3_601_000);
    await expect.poll(() => asked).toBe(3);
    await expect(picture).toHaveCount(1);
  } finally {
    await server.remove();
  }
});
