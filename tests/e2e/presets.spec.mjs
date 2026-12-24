import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let server;
test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock");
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
    const more = `event: values\ndata: ${JSON.stringify({ at: Date.now(), set: values })}\n\n`;
    let isLent = false;
    const lending = new TransformStream({
      transform(part, out) {
        out.enqueue(part);
        const text = new TextDecoder().decode(part);
        if (isLent || !text.includes("event: values") || !text.endsWith("\n\n")) return;
        isLent = true;
        out.enqueue(new TextEncoder().encode(more));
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
  const token = await server.start();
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
