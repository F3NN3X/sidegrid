// A font of Google's from the chooser to a display. What the server fetches from Google has a test of its own (crates/sidegrid-server/tests/
// fonts.rs): here its answer is made up, and nothing leaves this PC.
import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

const file = (weight) => readFileSync(`tests/fixtures/fonts/rajdhani-${weight}.ttf`);
let server;
test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock");
});
test.afterAll(() => server?.remove());

test("a chosen font is seen before it is used, and a display has it from here with nobody else there", async ({
  page: studio,
  context,
}) => {
  test.setTimeout(120_000);
  const token = await server.start();
  const { origin } = new URL(server.display());
  const api = (method, path, more = {}) =>
    context.request.fetch(origin + path, {
      ...more,
      method,
      headers: { Authorization: `Bearer ${token}`, ...more.headers },
    });
  const fonts = async () => (await (await api("GET", "/api/library")).json()).files;
  const screen = {
    format: 1,
    title: "Desk",
    size: { width: 800, height: 480 },
    grid: { columns: 4, rows: 2 },
    theme: "sidegrid/classic",
    pages: [
      {
        id: "one",
        title: "First",
        cards: [{ id: "day", widget: "sidegrid/value", at: [0, 0, 2, 2], settings: { value: "clock.day" } }],
      },
    ],
  };
  const made = await api("PUT", "/api/files/screens/desk", { data: screen, headers: { "If-None-Match": "*" } });
  expect(made.status(), await made.text()).toBe(201);
  const display = await (await context.browser().newContext()).newPage();
  const outside = [];
  for (const page of [display, studio])
    page.on("request", (request) => {
      if (/^https?:/.test(request.url()) && !/localhost|127\.0\.0\.1/.test(new URL(request.url()).hostname))
        outside.push(request.url());
    });
  await display.goto(server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  await api("POST", "/api/displays/pair", { data: { code, title: "Desk", screen: "mine/desk" } });
  const number = display.locator('[data-card="day"] .number').first();
  await expect(number).toBeVisible();
  const family = () => number.evaluate((one) => getComputedStyle(one).fontFamily);
  expect(await family()).not.toContain("sidegrid-");

  let times = 0;
  await studio.route("**/api/fonts", async (route) => {
    times += 1;
    const add = (name, weight) => api("POST", `/api/library?name=${name}`, { data: file(weight) });
    const first = await (await add("Rajdhani.ttf", 400)).json();
    await add("Rajdhani-700.ttf", 700);
    await route.fulfill({ status: 201, json: first });
  });
  await studio.goto(server.studio("theme/desk/one"));
  await giveToken(studio, token);
  const details = studio.getByRole("complementary", { name: "Details" });
  const dialog = studio.getByRole("dialog");
  const tryIt = async () => {
    await details.getByRole("button", { name: "Font of all text" }).first().click();
    await dialog.getByRole("radio", { name: "Google" }).click();
    await dialog.getByLabel("Search fonts").fill("rajdh");
    await dialog.getByRole("radio", { name: /^Rajdhani,/ }).click();
    await expect(dialog).toContainText("asks Google for this one font");
    await dialog.getByRole("button", { name: "Get it from Google" }).click();
    await expect
      .poll(() =>
        dialog
          .locator(".number")
          .first()
          .evaluate((one) => getComputedStyle(one).fontFamily),
      )
      .toContain("sidegrid-");
  };
  // Only seen: no display has it, and it goes again when it isn't used.
  await tryIt();
  expect(await family()).not.toContain("sidegrid-");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect.poll(async () => (await fonts()).length).toBe(0);

  await tryIt();
  await dialog.getByRole("button", { name: "Use it" }).click();
  await expect.poll(family).toContain("sidegrid-");
  expect(times).toBe(2);

  // Google is gone, and the display begins anew.
  await studio.unroute("**/api/fonts");
  await studio.close();
  await display.reload();
  await expect(number).toBeVisible();
  await expect.poll(family).toContain("sidegrid-");
  const loaded = await display.evaluate(() => [...document.fonts].map(({ weight, status }) => `${weight} ${status}`));
  expect(new Set(loaded)).toEqual(new Set(["400 loaded", "700 loaded"]));
  expect(outside).toEqual([]);
});
