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

test("a new screen from a size is on a display, and one that is deleted comes back to it", async ({
  page: studio,
  context,
}) => {
  await server.kill();
  const token = await server.start();
  const display = await context.newPage();
  await display.goto(server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  await studio.goto(server.studio("screens"));
  await giveToken(studio, token);
  await studio.getByRole("button", { name: "Add a display" }).click();
  await studio.getByLabel("Code").fill(code);
  await studio.getByLabel("Name").fill("Panel");
  await studio.getByRole("button", { name: "Let in" }).click();
  await expect(studio.getByRole("article", { name: "Panel" })).toBeVisible();

  await studio.getByRole("button", { name: "New screen" }).click();
  await studio.getByLabel("Name").fill("Kitchen");
  await studio.getByLabel("Another size").check();
  await studio.getByLabel("Width (px)").fill("600");
  await studio.getByLabel("Height (px)").fill("1024");
  await studio.getByLabel("Show it on").selectOption({ label: "Panel" });
  await studio.getByRole("button", { name: "Make it" }).click();
  await expect(studio).toHaveURL(/#edit\/kitchen/);
  await expect(display.locator('.stage[data-page="main"]')).toBeVisible();

  const get = async (path) => {
    const headers = { Authorization: `Bearer ${token}` };
    return (await context.request.get(new URL(path, server.display()).href, { headers })).json();
  };
  const shows = (screen) =>
    expect
      .poll(async () => (await get("/api/displays")).displays.find(({ title }) => title === "Panel").screen)
      .toBe(screen);
  await shows("mine/kitchen");
  expect((await get("/api/files/screens/kitchen")).size).toEqual({ width: 600, height: 1024 });

  // Another one is dragged onto it, and the first one is given back with the keyboard.
  await studio.goto(server.studio("screens"));
  const more = studio.getByRole("button", { name: "More for Kitchen", exact: true });
  await more.click();
  await studio.getByRole("menuitem", { name: "Duplicate" }).click();
  await studio
    .getByRole("button", { name: "Kitchen copy, settings" })
    .dragTo(studio.getByRole("button", { name: "Panel, settings" }));
  await shows("mine/kitchen-copy");
  await more.focus();
  await studio.keyboard.press("Enter");
  await studio.getByRole("menuitemradio", { name: "Show on Panel" }).focus();
  await studio.keyboard.press("Enter");
  await shows("mine/kitchen");

  await more.click();
  await studio.getByRole("menuitem", { name: "Delete" }).click();
  await expect(studio.getByRole("dialog")).toContainText("Panel shows it now");
  await studio.getByRole("dialog").getByRole("button", { name: "Delete" }).click();
  await expect(studio.getByRole("article", { name: "Kitchen", exact: true })).toBeHidden();
  await studio.getByRole("button", { name: "Take it back" }).click();
  await expect(studio.getByRole("article", { name: "Kitchen", exact: true })).toBeVisible();
  await shows("mine/kitchen");
});
