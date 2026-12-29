import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let server;

test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock");
});

test.afterAll(() => server?.remove());

const card = { id: "scenes", widget: "sidegrid/scenes", at: [0, 0, 4, 2], settings: { scenes: ["new-scene"] } };
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 800, height: 480 },
  grid: { columns: 4, rows: 2 },
  theme: "sidegrid/classic",
  pages: [
    { id: "main", title: "Main", cards: [card] },
    { id: "film", title: "Film", cards: [] },
  ],
};

test("a scene made in the studio is on the widget of a display, and its button runs it", async ({ page, context }) => {
  const token = await server.start();
  const api = async (method, path, data, headers = {}) => {
    const all = { Authorization: `Bearer ${token}`, ...headers };
    const done = await context.request.fetch(new URL(path, server.display()).href, { method, data, headers: all });
    const said = await done.text();
    expect(done.ok(), said).toBe(true);
    return said && JSON.parse(said);
  };
  await api("PUT", "/api/files/screens/desk", screen, { "If-None-Match": "*" });
  const display = await context.newPage();
  await display.goto(server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  await api("POST", "/api/displays/pair", { code, title: "Tablet", screen: "mine/desk" });
  await expect(display.getByText("Scene removed")).toBeVisible();

  await page.goto(server.studio("rules/scenes"));
  await giveToken(page, token);
  await page.getByRole("button", { name: "New scene" }).click();
  await page.getByRole("button", { name: "Choose action" }).click();
  await page.getByRole("menuitem", { name: "Go to a page" }).click();
  await page.getByLabel("Page", { exact: true }).selectOption({ label: "Film (Desk)" });
  await expect(page.getByText("Used on: Desk, page Main.")).toBeVisible();
  await page.getByRole("button", { name: "Try it" }).click();
  await expect(display.locator('.stage[data-page="film"]')).toBeVisible();
  await expect(page.getByRole("status").filter({ hasText: /Done|Ready/ })).toBeVisible();

  const { displays } = await api("GET", "/api/displays");
  await api("POST", `/api/do?display=${displays[0].id}`, { do: "screen.next" });
  await display.getByText("New scene").click();
  await expect(display.locator('.stage[data-page="film"]')).toBeVisible();
});
