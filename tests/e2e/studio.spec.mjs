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

test("a screen is edited, a display shows it at once, and nothing is lost while the server is gone", async ({
  page: studio,
  context,
}) => {
  let token = await server.start();
  const api = (method, path, more = {}) =>
    context.request.fetch(new URL(path, server.display()).href, {
      ...more,
      method,
      headers: { Authorization: `Bearer ${token}`, ...more.headers },
    });
  const made = await api("PUT", "/api/files/screens/desk", { data: screen, headers: { "If-None-Match": "*" } });
  expect(made.status(), await made.text()).toBe(201);
  const display = await context.newPage();
  await display.goto(server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  const letIn = await api("POST", "/api/displays/pair", { data: { code, title: "Tablet", screen: "mine/desk" } });
  expect(letIn.ok(), await letIn.text()).toBe(true);
  const onDisplay = (name) => display.getByRole("button", { name, exact: true });
  await expect(onDisplay("First")).toBeVisible();

  // Edit opens the one screen there is.
  const sent = [];
  studio.on("request", (request) => request.method() !== "GET" && sent.push(new URL(request.url()).pathname));
  await studio.goto(server.studio("edit"));
  await giveToken(studio, token);
  await expect(studio.getByText("Saved, live")).toBeVisible();
  const pages = studio.getByRole("navigation", { name: "Pages of the screen" });
  const rename = async (from, to) => {
    await pages.getByRole("button", { name: from }).dblclick();
    await studio.getByLabel("Name of the page").fill(to);
    await studio.keyboard.press("Enter");
  };
  await rename("First", "Morning");
  await expect(onDisplay("Morning")).toBeVisible();
  await studio.keyboard.press("Control+z");
  await expect(onDisplay("First")).toBeVisible();
  await studio.keyboard.press("Control+y");
  await expect(onDisplay("Morning")).toBeVisible();

  // The page under the frames isn't touched: a press chooses.
  await studio.getByRole("button", { name: /1 by 1 cells$/ }).click();
  await expect(studio.getByRole("button", { name: "Duplicate" })).toBeVisible();
  // A setting is on the display at once, and put back it leaves the file.
  const details = studio.getByRole("complementary", { name: "Details" });
  const saved = async () => (await api("GET", "/api/files/screens/desk")).json();
  const before = await saved();
  await details.getByLabel("Name", { exact: true }).fill("My weekday");
  await expect(display.getByText("My weekday")).toBeVisible();
  await details.getByRole("button", { name: "Put Name back" }).click();
  await expect(display.getByText("My weekday")).toBeHidden();
  expect(await saved()).toEqual(before);
  // Somewhere else the key isn't for the card.
  await pages.getByRole("button", { name: "Second" }).focus();
  await studio.keyboard.press("Delete");
  await studio.getByRole("button", { name: /1 by 1 cells$/ }).focus();
  await studio.keyboard.press("Delete");
  await expect(studio.getByText("Nothing is on this page yet.")).toBeVisible();
  await studio.keyboard.press("Control+z");
  await expect(studio.getByRole("button", { name: /1 by 1 cells$/ })).toBeVisible();

  // What is undone on another page is shown.
  await rename("Second", "Later");
  await pages.getByRole("button", { name: "Morning" }).click();
  // On a busy PC the key comes before the page, and then it is for the one before it.
  await expect(pages.getByRole("button", { name: "Morning" })).toHaveAttribute("aria-current", "page");
  await studio.keyboard.press("Control+z");
  await expect(pages.getByRole("button", { name: "Second" })).toHaveAttribute("aria-current", "page");
  await pages.getByRole("button", { name: "Morning" }).click();

  await server.kill();
  await expect(studio.getByText("The server is gone")).toBeVisible({ timeout: 15_000 });
  await rename("Second", "Evening");
  token = await server.start();
  await giveToken(studio, token);
  await expect(onDisplay("Evening")).toBeVisible({ timeout: 15_000 });
  await expect(studio.getByText("Saved, live")).toBeVisible({ timeout: 15_000 });
  await expect(onDisplay("Morning")).toBeVisible();
  // Its files, and which values it wants to hear of: nothing that does something.
  expect(sent.filter((path) => !/^\/api\/(files|live)\//.test(path))).toEqual([]);
});
