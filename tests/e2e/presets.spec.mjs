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
const SNOW =
  '<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><rect width="9" height="9" fill="white"/></svg>';

test("a cover behind a card can follow a value, and one that doesn't come takes its colours with it", async ({
  page,
}) => {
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
      if (!node.querySelector(".backdrop[data-there]")) return undefined;
      return { isMoved: node.querySelector(".body").hasAttribute("data-over") };
    });
  await expect.poll(async () => (await seen("light"))?.isMoved).toBe(true);
  expect(await seen("none")).toBeUndefined();
  // One of the user's own can follow a value.
  await expect.poll(async () => (await seen("follows"))?.isMoved).toBe(true);

  // One that doesn't come takes with it what the text had to be on the one before.
  await page.evaluate(() => window.say({ "media.cover": "/api/picture/gone" }));
  await expect.poll(() => seen("follows")).toBeUndefined();
  await expect(page.locator(".host:not([role=radiogroup] .host) .body[data-over]")).toHaveCount(0);
});
