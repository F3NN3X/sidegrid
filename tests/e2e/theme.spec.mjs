import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let server;
test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock");
});
test.afterAll(() => server?.remove());

const screen = (title) => ({
  format: 1,
  title,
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
});
const ember = {
  format: 1,
  title: "Ember",
  colors: { screen: "#101010", card: "#204060", text: "#f0f0f0", accent: "#ff8800" },
};

// Good test, it found this: a message was on the page twice.
test("a theme is tried without anybody seeing it, kept, changed on every screen that wears it, and taken back whole", async ({
  page: studio,
  context,
}) => {
  test.setTimeout(120_000);
  let token = await server.start();
  const api = (method, path, more = {}) =>
    context.request.fetch(new URL(path, server.display()).href, {
      ...more,
      method,
      headers: { Authorization: `Bearer ${token}`, ...more.headers },
    });
  const make = async (path, data) => {
    const made = await api("PUT", `/api/files/${path}`, { data, headers: { "If-None-Match": "*" } });
    expect(made.status(), await made.text()).toBe(201);
  };
  await make("themes/ember", ember);
  const shows = {};
  for (const [id, title] of [
    ["desk", "Desk"],
    ["hall", "Hall"],
  ]) {
    await make(`screens/${id}`, screen(title));
    // Each has a browser of its own: one browser is one display.
    const display = await (await context.browser().newContext()).newPage();
    await display.goto(server.display());
    const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
    const letIn = await api("POST", "/api/displays/pair", { data: { code, title, screen: `mine/${id}` } });
    expect(letIn.ok(), await letIn.text()).toBe(true);
    shows[id] = (color) => expect(display.locator('[data-card="day"]')).toHaveCSS("background-color", color);
    shows[`${id}Now`] = () =>
      display.locator('[data-card="day"]').evaluate((one) => getComputedStyle(one).backgroundColor);
    await expect(display.locator('[data-card="day"]')).toBeVisible();
  }
  const classic = await shows.deskNow();
  const [blue, red] = [/0\.12549\d* 0\.25098\d* 0\.37647\d*/, /0\.66666\d* 0 0/];

  const sent = [];
  studio.on("request", (request) => request.method() !== "GET" && sent.push(new URL(request.url()).pathname));
  const writes = () => sent.filter((path) => path.startsWith("/api/files/"));
  await studio.goto(server.studio("theme/desk/one"));
  await giveToken(studio, token);
  const button = (name) => studio.getByRole("button", { name, exact: true });
  const details = studio.getByRole("complementary", { name: "Details" });
  const drawn = studio.locator('main [data-card="day"]');
  await expect(details.getByText("It is seen on Hall too.")).toBeVisible();

  // Tried by the keys alone: it is on the page here, and nowhere else.
  await studio.getByRole("radio", { name: "Ember" }).focus();
  await studio.keyboard.press("Enter");
  await expect(drawn).toHaveCSS("background-color", blue);
  await expect(details.getByText("Yours, preview only")).toBeVisible();
  await button("Go back").focus();
  await studio.keyboard.press("Enter");
  await expect(drawn).toHaveCSS("background-color", classic);
  await studio.getByRole("radio", { name: "Ember" }).click();
  await expect(drawn).toHaveCSS("background-color", blue);
  await studio.keyboard.press("Escape");
  await expect(button("Apply theme")).toBeHidden();
  expect(writes()).toEqual([]);
  expect(await shows.deskNow()).toBe(classic);

  await studio.getByRole("radio", { name: "Ember" }).click();
  await button("Apply theme").click();
  await shows.desk(blue);
  expect(await shows.hallNow()).toBe(classic);
  await studio.keyboard.press("Control+z");
  await shows.desk(classic);

  // Classic is changed, and both wear it.
  await details.getByLabel("Card", { exact: true }).fill("#aa0000");
  await shows.desk(red);
  await shows.hall(red);
  await expect(studio.getByRole("banner").getByText("Saved and live")).toBeVisible();
  await server.kill();
  await expect(studio.getByRole("banner").getByText("Server disconnected")).toBeVisible({ timeout: 15_000 });
  token = await server.start();
  await studio.reload();
  await giveToken(studio, token);
  await expect(drawn).toHaveCSS("background-color", red);
  await shows.hall(red);
  // Another theme and back: the change is still there.
  await studio.getByRole("radio", { name: "Ember" }).click();
  await expect(drawn).toHaveCSS("background-color", blue);
  await button("Go back").click();
  await expect(drawn).toHaveCSS("background-color", red);

  // A part is changed where it is pressed.
  const box = await drawn.boundingBox();
  await studio.mouse.click(box.x + 4, box.y + box.height - 4);
  await expect(details.getByRole("heading", { name: "Card" })).toBeVisible();
  await details.getByLabel("Filled with").selectOption("accent");
  await expect(drawn).not.toHaveCSS("background-color", red);
  await studio.keyboard.press("Escape");
  await button("Reset all 2 changes").click();
  await shows.desk(classic);
  await shows.hall(classic);
  await studio.keyboard.press("Control+z");
  await expect(button("Reset all 2 changes")).toBeVisible();

  // The theme as it is now becomes one of the user's own, and Classic can go back without it.
  await studio.keyboard.press("Control+z");
  await shows.hall(red);
  await button("Save as theme").click();
  await studio.getByLabel("Theme name").fill("My red");
  await studio.keyboard.press("Enter");
  await expect(details.getByRole("heading", { name: "My red" })).toBeVisible();
  await expect(drawn).toHaveCSS("background-color", red);
  await button("Apply to other screens").click();
  await studio.getByRole("checkbox", { name: "Hall" }).check();
  await button("Apply theme").click();
  await expect(studio.getByRole("dialog")).toBeHidden();
  await expect.poll(async () => (await (await api("GET", "/api/files/screens/hall")).json()).theme).toBe("mine/my-red");
  await studio.keyboard.press("Control+z");
  await expect
    .poll(async () => (await (await api("GET", "/api/files/screens/hall")).json()).theme)
    .toBe("sidegrid/classic");

  // An agent gets a folder and a text. What it saves is seen, also a mistake.
  await button("Create with an agent").click();
  await studio.getByLabel("Theme name").fill("Moss");
  await button("Create folder").click();
  const folder = await studio.getByLabel("Folder").inputValue();
  expect(existsSync(join(folder, "AGENTS.md"))).toBe(true);
  expect(readdirSync(join(server.folder, "mine/themes")).sort()).toEqual(["ember", "moss", "my-red"]);
  await expect(studio.getByLabel("Prompt")).toHaveValue(/Read AGENTS\.md there first/);
  await button("Done").click();
  await expect(details.getByText("Yours, preview only")).toBeVisible();
  // Only its files, and what it wants to hear of: no program and no agent.
  expect(sent.filter((path) => !/^\/api\/(files|live)\//.test(path))).toEqual([]);

  await studio.getByRole("banner").getByRole("button", { name: "Edit", exact: true }).click();
  // Only Edit has a button on each card.
  await expect(studio.locator('main button[data-card="day"]')).toBeVisible();
});
