import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let server;

test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock");
});

test.afterAll(() => server?.remove());

const card = { id: "day", widget: "sidegrid/value", at: [0, 0, 1, 1], settings: { value: "clock.day" } };
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 800, height: 480 },
  grid: { columns: 4, rows: 2 },
  theme: "sidegrid/classic",
  pages: [
    { id: "one", title: "First", cards: [card] },
    { id: "two", title: "Second", cards: [] },
  ],
  pinned: [{ id: "rail", edge: "left", size: 64, rail: [{ pages: true }] }],
};
// The day has always begun, so both hold.
const always = { value: "clock.day", above: -1 };
const rules = [{ id: "always", when: always, page: "two", for: 0 }];
const alerts = [{ id: "late", title: "It is late", severity: "danger", when: always, look: { seconds: 0 } }];

test("a display is let in by its code, and shows what the rules, a finger and the alerts say", async ({
  page,
  context,
}) => {
  let token = await server.start();
  const put = server.put(page.request, () => token);
  await put("/api/files/screens/desk", screen);

  await page.goto(server.display());
  const code = page.getByRole("heading", { name: /^[A-Z]{6}$/ });
  const typed = await code.textContent();
  // Loaded again, it waits with the same one.
  await page.reload();
  await expect(code).toHaveText(typed);

  const studio = await context.newPage();
  await studio.goto(server.studio("screens"));
  await giveToken(studio, token);
  await studio.getByRole("button", { name: "Add a display" }).click();
  await studio.getByRole("menuitem", { name: "A browser or another device" }).click();
  await studio.getByLabel("Code").fill(typed.toLowerCase());
  await studio.getByLabel("Name").fill("Tablet");
  await studio.getByRole("button", { name: "Pair" }).click();
  await studio.getByRole("button", { name: "Tablet, settings" }).click();
  const details = studio.getByRole("complementary", { name: "Details" });
  await expect(details).toContainText("Connected");
  await details.getByLabel("Screen", { exact: true }).selectOption("mine/desk");

  const shown = (id) => page.locator(`.stage[data-page="${id}"]`);
  await expect(shown("one")).toBeVisible();
  await expect(page.getByText("Day progress")).toBeVisible();

  // What several fingers do is chosen for the display, and is on it at once.
  for (const title of ["More", "Multi-finger gestures"]) await details.locator("summary", { hasText: title }).click();
  await details.getByRole("button", { name: "Choose action" }).nth(2).click();
  await studio.getByRole("menuitem", { name: "Go to a page" }).click();
  await details.getByLabel("Page", { exact: true }).last().selectOption("two");
  await expect(page.locator(".stage[data-gestures]")).toBeVisible();
  const client = await context.newCDPSession(page);
  const points = [200, 300, 400].map((x, id) => ({ x, y: 300, id }));
  const touch = (type, touchPoints) => client.send("Input.dispatchTouchEvent", { type, touchPoints });
  // It goes to the first page until the display has heard of the second one, and nothing on it says which it has.
  await expect(async () => {
    await touch("touchStart", points);
    await touch("touchEnd", []);
    await expect(shown("two")).toBeVisible({ timeout: 1000 });
  }).toPass({ timeout: 25_000 });
  await expect(page.locator(".fault .strip")).toHaveCount(0);

  await put("/api/files/screens/desk", { ...screen, rules });
  await expect(shown("two")).toBeVisible();
  await page.getByRole("button", { name: "First" }).click();
  await expect(shown("one")).toBeVisible();

  await put("/api/files/alerts", { format: 1, alerts });
  const alert = page.getByRole("alert");
  await expect(alert).toContainText("It is late");
  // Nothing counts in the moment it comes.
  await page.waitForTimeout(1000);
  await alert.getByRole("button", { name: "Seen" }).click();
  await expect(alert).toBeHidden();

  // Told to load anew, it does so once.
  await page.evaluate(() => document.documentElement.setAttribute("data-before", ""));
  const headers = { Authorization: `Bearer ${token}` };
  const control = `${new URL(server.display()).origin}/api/control`;
  expect((await page.request.post(control, { headers, data: { reload: true } })).status()).toBe(204);
  await expect(page.locator("html[data-before]")).toHaveCount(0);
  await expect(shown("one")).toBeVisible();

  // It is back by itself, at the page the rules say, and what still holds is said once more.
  await server.kill();
  await expect(page.getByText("Not connected.")).toBeVisible({ timeout: 15_000 });
  token = await server.start();
  await expect(shown("two")).toBeVisible({ timeout: 15_000 });
  await expect(alert).toContainText("It is late");

  await giveToken(studio, token);
  // Studio tells it apart from the screen that was chosen.
  await expect(studio.getByRole("article", { name: "Tablet" })).toContainText("Now: Second, by a rule");
  await details.getByRole("button", { name: "Unpair" }).click();
  await details.getByText("Its settings will be kept.").waitFor();
  await details.getByRole("button", { name: "Unpair" }).click();
  await expect(page.getByRole("heading", { name: /^[A-Z]{6}$/ })).toBeVisible();
});

test("a display called Remote comes back as the display it was", async ({ page, context }) => {
  await server.kill();
  const token = await server.start();
  await page.goto(server.display());
  const code = page.getByRole("heading", { name: /^[A-Z]{6}$/ });
  const studio = await context.newPage();
  await studio.goto(server.studio("screens"));
  await giveToken(studio, token);
  const dialog = studio.getByRole("dialog");
  await studio.getByRole("button", { name: "Add a display" }).click();
  await studio.getByRole("menuitem", { name: "A browser or another device" }).click();
  await dialog.getByLabel("Code").fill(await code.textContent());
  await dialog.getByLabel("Name").fill("Remote");
  await dialog.getByRole("button", { name: "Pair" }).click();
  await expect(code).toBeHidden();
  await studio.getByRole("button", { name: "Remote, settings" }).click();
  const details = studio.getByRole("complementary", { name: "Details" });
  await details.getByRole("button", { name: "Unpair" }).click();
  await details.getByText("Its settings will be kept.").waitFor();
  await details.getByRole("button", { name: "Unpair" }).click();
  await expect(code).toBeVisible();

  await details.getByRole("button", { name: "Pair again" }).click();
  await expect(dialog.getByLabel("Device type").locator("option:checked")).toHaveText("Remote, again");
  await dialog.getByLabel("Code").fill(await code.textContent());
  await dialog.getByRole("button", { name: "Pair" }).click();
  await expect(details).toContainText("Connected");
  await expect(code).toBeHidden();
});

test("a copied address opens the display in a fresh browser without a code, and another one ends it", async ({
  page: studio,
  browser,
}) => {
  await server.kill();
  const token = await server.start();
  await studio.goto(server.studio("screens"));
  await giveToken(studio, token);
  await studio.getByRole("button", { name: "Add a display" }).click();
  await studio.getByRole("menuitem", { name: "In Rust Panel" }).click();
  const dialog = studio.getByRole("dialog", { name: "In Rust Panel" });
  await dialog.getByLabel("Name").fill("Panel");
  await dialog.getByRole("button", { name: "Generate address" }).click();
  const address = await dialog.getByLabel("Address").inputValue();
  await dialog.getByRole("button", { name: "Done" }).click();
  const fresh = await browser.newContext();
  const display = await fresh.newPage();
  await display.goto(address);
  const code = display.getByRole("heading", { name: /^[A-Z]{6}$/ });
  await expect(display.locator(".stage")).toBeVisible();
  await expect(code).toBeHidden();

  const details = studio.getByRole("complementary", { name: "Details" });
  await expect(details).toContainText("Connected");
  await details.getByRole("button", { name: "In Rust Panel" }).click();
  await expect(dialog).toContainText("will stop working");
  await dialog.getByRole("button", { name: "Generate address" }).click();
  expect(await dialog.getByLabel("Address").inputValue()).not.toBe(address);
  await expect(code).toBeVisible();
  await fresh.close();
});

// Good test: without the reason in sight, Pair seems to do nothing, and nobody gets any further.
test("a refused code says why at the code, in the smallest window too, and can be typed again", async ({
  page,
  context,
}) => {
  await server.kill();
  const token = await server.start();
  await page.goto(server.display());
  const code = page.getByRole("heading", { name: /^[A-Z]{6}$/ });
  const typed = await code.textContent();
  const studio = await context.newPage();
  await studio.setViewportSize({ width: 800, height: 560 });
  await studio.goto(server.studio("screens"));
  await giveToken(studio, token);
  await studio.getByRole("button", { name: "Add a display" }).click();
  await studio.getByRole("menuitem", { name: "A browser or another device" }).click();
  const dialog = studio.getByRole("dialog");
  const field = dialog.getByLabel("Code");
  const why = dialog.getByRole("alert");
  const sent = [];
  studio.on("request", (request) => request.url().endsWith("/api/displays/pair") && sent.push(request.postDataJSON()));

  await field.fill("AB");
  await dialog.getByRole("button", { name: "Pair" }).click();
  await expect(why).toBeInViewport({ ratio: 1 });
  expect(sent).toEqual([]);

  // No code has a Z.
  await field.fill("zzz-zzz");
  await dialog.getByRole("button", { name: "Pair" }).click();
  await expect(why).toContainText("Invalid or expired code");
  await expect(why).toBeInViewport({ ratio: 1 });
  // It is selected, so what is typed next takes its place.
  await expect(field).toBeFocused();
  await studio.keyboard.type(` ${typed.slice(0, 3).toLowerCase()} ${typed.slice(3).toLowerCase()} `);
  await expect(why).toBeHidden();
  await studio.keyboard.press("Enter");
  await expect(dialog).toBeHidden();
  await expect(code).toBeHidden();
  expect(sent.map((one) => one.code)).toEqual(["ZZZZZZ", typed]);
});
