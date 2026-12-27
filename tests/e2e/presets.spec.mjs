import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let server;
let token;
test.beforeAll(async () => {
  test.setTimeout(600_000);
  server = ownServer("clock");
  token = await server.start();
});
test.afterAll(() => server?.remove());

/** What is on a card and what went, once it has its size. */
const partsOf = (host) => {
  const body = host.shadowRoot?.querySelector(".body[data-fitted]");
  if (!body || body.querySelector(".picture[data-wanted]:not([data-there])")) return undefined;
  // Each says whether it went.
  const gone = (node) => node.closest("[data-dropped], [data-too-small]") !== null;
  return [...body.querySelectorAll(".text, .number, .clock, .bar, .picture")].map(
    (node) => `${node.classList[0]} ${gone(node)}`,
  );
};

/** Music that nobody plays, with a cover: put in after what the server says itself. Its picture is made up as well. */
const music = { "media.title": "Lantern", "media.artist": "Harbour", "media.album": "Meadow", "media.playing": true };
const lent = { ...music, "media.position": 90, "media.length": 240, "media.cover": "/api/picture/made-up" };
const lend = (values) => {
  const real = window.fetch.bind(window);
  window.fetch = async (path, options) => {
    const answer = await real(path, options);
    if (!/^\/api\/live(\?|$)/.test(new URL(path, location.href).pathname) || !answer.body) return answer;
    const more = (set) =>
      new TextEncoder().encode(`event: values\ndata: ${JSON.stringify({ at: Date.now(), set })}\n\n`);
    let isLent = false;
    const lending = new TransformStream({
      transform(part, out) {
        out.enqueue(part);
        const text = new TextDecoder().decode(part);
        if (isLent || !text.includes("event: values") || !text.endsWith("\n\n")) return;
        isLent = true;
        out.enqueue(more(values));
        window.say = (set) => out.enqueue(more(set));
      },
    });
    return new Response(answer.body.pipeThrough(lending), { status: answer.status, headers: answer.headers });
  };
};
const COVER =
  '<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><rect width="9" height="9" fill="teal"/></svg>';

const CARDS = [
  { widget: "clock", presets: ["One line", "Standard"], has: "text false" },
  {
    widget: "now-playing",
    presets: ["Record", "Sound", "Standard"],
    has: "picture false",
    more: { scale: 0.7, settings: { keys: false } },
  },
];

test("a preset's picture has on it what the card has with that preset, on a low card too", async ({ page }) => {
  await page.addInitScript(lend, lent);
  await page.route("**/api/picture/made-up", (route) => route.fulfill({ contentType: "image/svg+xml", body: COVER }));
  const headers = { authorization: `Bearer ${token}`, "content-type": "application/json", "if-none-match": "*" };
  for (const { widget, presets, has, more } of CARDS) {
    const screen = {
      format: 1,
      title: "Low",
      size: { width: 480, height: 107 },
      grid: { columns: 1, rows: 1, gap: 0, pad: 10 },
      theme: "sidegrid/classic",
      pages: [
        { id: "one", title: "One", cards: [{ id: "one", widget: `sidegrid/${widget}`, at: [0, 0, 1, 1], ...more }] },
      ],
    };
    const asked = { method: "PUT", headers, body: JSON.stringify(screen) };
    expect((await fetch(`${server.display()}api/files/screens/${widget}`, asked)).status).toBe(201);
    await page.goto("about:blank");
    await page.goto(server.studio(`edit/${widget}`));
    await giveToken(page, token);
    await page.getByRole("button", { name: /1 by 1 cells$/ }).click();
    const card = page.locator(".host:not([role=radiogroup] .host)");
    for (const name of presets) {
      const preset = page.getByRole("radiogroup", { name: "Presets" }).getByRole("radio", { name, exact: true });
      await preset.scrollIntoViewIfNeeded();
      const picture = preset.locator(".host");
      const parts = async () => (await picture.evaluate(partsOf)) ?? [];
      await expect.poll(parts, `${widget}, ${name}`).toContain(has);
      const promised = await picture.evaluate(partsOf);
      await preset.click();
      await expect(preset).toBeChecked();
      await expect.poll(() => card.evaluate(partsOf), `${widget}, ${name}`).toEqual(promised);
    }
  }
});

test("Edit says when the pictures have example values, and when a title has no room", async ({ page }) => {
  const headers = { authorization: `Bearer ${token}`, "content-type": "application/json", "if-none-match": "*" };
  const screen = {
    format: 1,
    title: "Notes",
    size: { width: 480, height: 160 },
    grid: { columns: 2, rows: 2, gap: 8, pad: 8 },
    theme: "sidegrid/classic",
    pages: [
      {
        id: "one",
        title: "One",
        cards: [
          { id: "music", widget: "sidegrid/now-playing", at: [0, 0, 1, 1] },
          { id: "month", widget: "sidegrid/month", at: [1, 0, 1, 1], title: "Mine" },
        ],
      },
    ],
  };
  const asked = { method: "PUT", headers, body: JSON.stringify(screen) };
  expect((await fetch(`${server.display()}api/files/screens/notes`, asked)).status).toBe(201);
  await page.goto("about:blank");
  await page.goto(server.studio("edit/notes"));
  await giveToken(page, token);
  await page.locator('button[data-card="music"]').click();
  await expect(page.getByText("Example values", { exact: true })).toBeVisible();
  const note = page.getByText("Not shown: the card has no room for it.");
  await expect(note).toHaveCount(0);
  await page.locator('button[data-card="month"]').click();
  await expect(note).toBeVisible();
});

const SNOW =
  '<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><rect width="9" height="9" fill="white"/></svg>';

test("a cover behind it is as it was, or as the card says, or as faint as the text needs", async ({ page }) => {
  await page.addInitScript(lend, lent);
  await page.route("**/api/picture/made-up", (route) => route.fulfill({ contentType: "image/svg+xml", body: SNOW }));
  const headers = { authorization: `Bearer ${token}`, "content-type": "application/json", "if-none-match": "*" };
  const card = (id, y, settings, backdrop) => ({
    ...{ id, widget: "sidegrid/now-playing", at: [0, y, 1, 1], settings },
    ...(backdrop && { backdrop }),
  });
  const screen = {
    format: 1,
    title: "Covers",
    size: { width: 640, height: 600 },
    grid: { columns: 1, rows: 5, gap: 0, pad: 0 },
    theme: "sidegrid/classic",
    pages: [
      {
        id: "one",
        title: "One",
        cards: [
          card("before", 0, { behind: true }),
          card("said", 1, { ground: "cover" }, { dim: 30, blur: 4 }),
          card("light", 2, { ground: "cover", covered: 0 }),
          card("none", 3, { ground: "none", look: "cover" }),
          card("follows", 4, { ground: "picture", picture: "{media.cover}", covered: 0 }),
        ],
      },
    ],
  };
  const asked = { method: "PUT", headers, body: JSON.stringify(screen) };
  expect((await fetch(`${server.display()}api/files/screens/covers`, asked)).status).toBe(201);
  await page.goto("about:blank");
  await page.goto(server.studio("edit/covers"));
  await giveToken(page, token);
  const seen = (id) =>
    page.locator(`.host:not([role=radiogroup] .host) .card[data-card="${id}"]`).evaluate((node) => {
      const layer = node.querySelector(".backdrop[data-there]");
      if (!layer) return undefined;
      const { opacity, filter } = getComputedStyle(layer.querySelector("img"));
      return { opacity: Number(opacity), filter, isMoved: node.querySelector(".body").hasAttribute("data-over") };
    });
  await expect.poll(() => seen("before")).toEqual({ opacity: 0.2, filter: "none", isMoved: false });
  await expect.poll(() => seen("said")).toEqual({ opacity: 0.7, filter: "blur(4px)", isMoved: false });
  await expect.poll(async () => (await seen("light"))?.isMoved).toBe(true);
  const light = await seen("light");
  expect(light.filter).toBe("blur(28px)");
  // White on white would be all of it.
  expect(light.opacity).toBeGreaterThan(0.2);
  expect(light.opacity).toBeLessThan(0.6);
  expect(await seen("none")).toBeUndefined();
  // One of the user's own can follow a value.
  await expect.poll(async () => (await seen("follows"))?.isMoved).toBe(true);

  // One place for it: what a card has of its own stands beside only where it has any.
  const own = page.getByText("Picture behind it");
  await page.locator('button[data-card="light"]').click();
  await expect(page.getByRole("region", { name: "Background" }).getByText("Covered", { exact: true })).toBeVisible();
  await expect(own).toHaveCount(0);
  await page.locator('button[data-card="said"]').click();
  await own.click();
  await page.getByRole("button", { name: "Use only Background" }).click();
  await expect(own).toHaveCount(0);
  await expect.poll(async () => (await seen("said"))?.filter).toBe("blur(28px)");
  await page.getByRole("button", { name: "Undo (Ctrl+Z)" }).click();
  await expect(own).toBeVisible();
  await expect.poll(async () => (await seen("said"))?.filter).toBe("blur(4px)");

  // Switched off while it moves, it lies as it did before.
  await page.locator('button[data-card="light"]').click();
  const moves = page.getByRole("region", { name: "Background" }).getByRole("switch", { name: /^Moves slowly/ });
  const layer = page.locator('.host:not([role=radiogroup] .host) .card[data-card="light"] .backdrop');
  await moves.click();
  await expect(layer).toHaveAttribute("data-drift", "");
  await moves.click();
  await expect(layer).not.toHaveAttribute("data-drift");

  // One that doesn't come takes with it what the text had to be on the one before.
  await page.evaluate(() => window.say({ "media.cover": "/api/picture/gone" }));
  await expect.poll(() => seen("follows")).toBeUndefined();
  await expect(page.locator(".host:not([role=radiogroup] .host) .body[data-over]")).toHaveCount(0);
});
