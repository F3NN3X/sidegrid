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

const clock = (id, at) => ({ id, widget: "sidegrid/clock", at });
const screen = {
  format: 1,
  title: "Strip",
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 6, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [
    { id: "one", title: "First", cards: [clock("left", [0, 0, 6, 1]), clock("right", [6, 0, 6, 6])] },
    { id: "two", title: "Second", cards: [clock("all", [0, 0, 12, 6])] },
  ],
};

test("a screen gets another size, its display goes on showing it, and it can be undone", async ({
  page: studio,
  context,
}) => {
  const api = (method, path, more = {}) =>
    context.request.fetch(new URL(path, server.display()).href, {
      ...more,
      method,
      headers: { Authorization: `Bearer ${token}`, ...more.headers },
    });
  const made = await api("PUT", "/api/files/screens/strip", { data: screen, headers: { "If-None-Match": "*" } });
  expect(made.status(), await made.text()).toBe(201);
  const saved = async () => (await api("GET", "/api/files/screens/strip")).json();
  const display = await context.newPage();
  await display.goto(server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  const letIn = await api("POST", "/api/displays/pair", { data: { code, title: "Tablet", screen: "mine/strip" } });
  expect(letIn.ok(), await letIn.text()).toBe(true);
  await expect(display.locator(".card")).toHaveCount(2);

  await studio.goto(server.studio("screens/screen/strip"));
  await giveToken(studio, token);
  await studio.getByRole("button", { name: "Resize…" }).click();
  const question = studio.getByRole("dialog", { name: "Resize “Strip”" });
  await question.getByRole("radio", { name: /^Custom size/ }).check();
  await question.getByLabel("Width (px)").fill("2560");
  await question.getByLabel("Height (px)").fill("720");
  await question.getByRole("button", { name: "Resize" }).click();
  await expect(question).toBeHidden();
  // Of nearly the same shape, everything lies as it did, also with a card that is too low for its widget.
  await expect.poll(async () => (await saved()).size).toEqual({ width: 2560, height: 720 });
  expect((await saved()).pages.map(({ cards }) => cards.map(({ id, at }) => [id, at]))).toEqual(
    screen.pages.map(({ cards }) => cards.map(({ id, at }) => [id, at])),
  );
  await expect(display.locator(".card")).toHaveCount(2);

  // Upright, from Edit: every widget is there still.
  await studio.goto(server.studio("edit/strip/one"));
  await studio.getByRole("button", { name: "Preview another size" }).click();
  // A window can still get its size after it opened: the menu goes along, and closes for nobody.
  const item = studio.getByRole("menuitem", { name: "Resize screen…" });
  await expect(item).toBeVisible();
  const { width, height } = studio.viewportSize();
  await studio.setViewportSize({ width: width - 40, height: height - 30 });
  await studio.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
  await item.click();
  await question.getByRole("radio", { name: /^Custom size/ }).check();
  await question.getByLabel("Width (px)").fill("800");
  await question.getByLabel("Height (px)").fill("1280");
  await question.getByRole("button", { name: "Resize" }).click();
  await expect(question).toBeHidden();
  await expect.poll(async () => (await saved()).size).toEqual({ width: 800, height: 1280 });
  const cards = (await saved()).pages.flatMap((page) => page.cards.map(({ id }) => id));
  expect(cards.toSorted()).toEqual(["all", "left", "right"]);

  // Both can be taken back, one after the other.
  await studio.locator("body").press("Control+z");
  await expect.poll(async () => (await saved()).size).toEqual({ width: 2560, height: 720 });
  await studio.locator("body").press("Control+z");
  await expect.poll(async () => (await saved()).size).toEqual(screen.size);
  expect((await saved()).pages.map(({ cards }) => cards.map(({ at }) => at))).toEqual(
    screen.pages.map(({ cards }) => cards.map(({ at }) => at)),
  );
});
