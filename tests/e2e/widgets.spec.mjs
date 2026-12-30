import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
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

const card = (id, at) => ({ id, widget: "sidegrid/value", at, settings: { value: "clock.day" } });
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 800, height: 480 },
  grid: { columns: 4, rows: 2 },
  theme: "sidegrid/classic",
  pages: [
    { id: "full", title: "Full", cards: [card("all", [0, 0, 4, 2])] },
    { id: "free", title: "Free", cards: [card("day", [0, 0, 1, 1])] },
  ],
};

// Good test, it found this: a widget that a page had just got was deleted without a question.
test("a widget is copied, put on a page and is on a display, and comes back after it was deleted there", async ({
  page: studio,
  context,
}) => {
  const api = (method, path, more = {}) =>
    context.request.fetch(new URL(path, server.display()).href, {
      ...more,
      method,
      headers: { Authorization: `Bearer ${token}`, ...more.headers },
    });
  const made = await api("PUT", "/api/files/screens/desk", { data: screen, headers: { "If-None-Match": "*" } });
  expect(made.status(), await made.text()).toBe(201);
  const saved = async () => (await api("GET", "/api/files/screens/desk")).json();
  const display = await context.newPage();
  await display.goto(server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  const letIn = await api("POST", "/api/displays/pair", { data: { code, title: "Tablet", screen: "mine/desk" } });
  expect(letIn.ok(), await letIn.text()).toBe(true);

  await studio.goto(server.studio("widgets"));
  await giveToken(studio, token);
  const tile = (name) => studio.locator(`main [data-widget="${name}"]`);
  const details = studio.getByRole("complementary", { name: "Details" });
  await studio.getByLabel("Search the widgets").fill("clock");
  await tile("sidegrid/clock").click();
  await details.getByRole("button", { name: "Customise a copy" }).click();
  await studio.getByLabel("Name").fill("My hours");
  await studio.keyboard.press("Enter");
  // It is what the details are about at once.
  await expect(details.getByRole("heading", { name: "My hours" })).toBeVisible();
  await expect(tile("mine/my-hours")).toHaveAttribute("aria-pressed", "true");
  await expect(details.getByText("Not used on any page.")).toBeVisible();

  // Where it has no room is said before, and Edit opens where it has.
  await details.getByRole("button", { name: "Add to page" }).click();
  const pages = studio.getByRole("list", { name: "Pages" });
  await expect(pages.getByRole("button", { name: /^Full/ })).toBeDisabled();
  await pages.getByRole("button", { name: "Free" }).click();
  await expect(studio).toHaveURL(/#edit\/desk\/free$/);
  await expect(studio.getByRole("button", { name: /^My hours, \d by \d cells$/ })).toBeFocused();
  await expect
    .poll(async () => (await saved()).pages[1].cards.map(({ widget }) => widget))
    .toEqual(["sidegrid/value", "mine/my-hours"]);
  expect((await saved()).pages[0]).toEqual(screen.pages[0]);
  await api("POST", "/api/control", { data: { display: "tablet", page: "free" } });
  const shown = display.locator('.card[data-card="my-hours"]');
  await expect(shown).toContainText(/\d\d:\d\d/);

  // Before it goes, it is said where it is. Then it can be taken back, and is there again.
  await studio.goBack();
  await tile("mine/my-hours").click();
  await details.getByRole("button", { name: "Delete" }).click();
  const question = studio.getByRole("dialog", { name: "Delete My hours?" });
  await expect(question).toContainText("DeskFree");
  // Another window saves it meanwhile: that one isn't deleted before the user is asked about it.
  const path = "/api/files/widgets/my-hours";
  const now = await api("GET", path);
  const renamed = { ...(await now.json()), title: "Our hours" };
  const headers = { "If-Match": now.headers().etag };
  expect((await api("PUT", path, { data: renamed, headers })).status()).toBe(200);
  await question.getByRole("button", { name: "Delete" }).click();
  const again = studio.getByRole("dialog", { name: "Delete Our hours?" });
  await expect(again).toContainText("DeskFree");
  expect((await api("GET", path)).status()).toBe(200);
  await again.getByRole("button", { name: "Delete" }).click();
  await expect(tile("mine/my-hours")).toBeHidden();
  await expect(shown).not.toContainText(/\d\d:\d\d/);
  await studio.getByRole("button", { name: "Undo delete · Our hours" }).click();
  await expect(tile("mine/my-hours")).toBeVisible();
  await expect(shown).toContainText(/\d\d:\d\d/);
});

test("a widget that breaks while the studio is open is deleted as it was seen, and not as it was changed since", async ({
  page: studio,
}) => {
  const made = await studio.request.post(`${server.display()}api/files/widgets/torn/copy`, {
    headers: { Authorization: `Bearer ${token}` },
    data: { from: "sidegrid/clock", title: "Torn" },
  });
  expect(made.status(), await made.text()).toBe(201);
  const file = join(server.folder, "mine/widgets/torn/widget.json");
  const whole = readFileSync(file, "utf8");
  await studio.goto(server.studio("widgets"));
  await giveToken(studio, token);
  await expect(studio.locator('main [data-widget="mine/torn"]')).toBeVisible();

  writeFileSync(file, "{ half");
  const broken = studio.getByRole("listitem").filter({ hasText: "Widget file error" });
  await expect(broken).toBeVisible();
  // It is put right by hand just before it goes, and the page hasn't heard of it.
  const changed = whole.replace("Torn", "Torn no more");
  await studio.route(
    "**/api/files/widgets/torn",
    async (route) => {
      writeFileSync(file, changed);
      await route.continue();
    },
    { times: 1 },
  );
  await broken.getByRole("button", { name: "Delete" }).click();
  await expect(studio.getByText("Couldn't delete torn.")).toBeVisible();
  expect(readFileSync(file, "utf8")).toBe(changed);
  await expect(studio.locator('main [data-widget="mine/torn"]')).toBeVisible();

  writeFileSync(file, "{ half again");
  await expect(broken).toBeVisible();
  await broken.getByRole("button", { name: "Delete" }).click();
  await expect(studio.getByRole("button", { name: "Undo delete · torn" })).toBeVisible();
  expect(() => readFileSync(file)).toThrow();
});

test("what a backup brings back isn't offered to take back any more", async ({ page: studio }) => {
  const ask = async (method, path, data, more) => {
    const headers = { Authorization: `Bearer ${token}`, ...more };
    const answer = await studio.request.fetch(`${server.display()}api/${path}`, { method, headers, data });
    expect(answer.ok(), await answer.text()).toBe(true);
    return answer;
  };
  await ask("PUT", "files/screens/den", { ...screen, title: "Den" }, { "If-None-Match": "*" });
  await ask("POST", "files/widgets/dial/copy", { from: "sidegrid/value", title: "Dial" });
  const { name } = await (await ask("POST", "backups")).json();

  await studio.goto(server.studio("widgets"));
  await giveToken(studio, token);
  const tile = studio.locator('main [data-widget="mine/dial"]');
  await tile.click();
  await studio.getByRole("complementary", { name: "Details" }).getByRole("button", { name: "Delete" }).click();
  const widgetBack = studio.getByRole("button", { name: "Undo delete · Dial" });
  await expect(widgetBack).toBeVisible();
  const goTo = (section) => studio.evaluate((to) => location.assign(`#${to}`), section);
  await goTo("screens");
  await studio.getByRole("button", { name: "More options for Den", exact: true }).click();
  await studio.getByRole("menuitem", { name: "Delete" }).click();
  const screenBack = studio.getByRole("button", { name: "Undo delete · Den" });
  await expect(screenBack).toBeVisible();

  await ask("POST", `backups/${name}/restore`, { accept: true });
  await expect(studio.getByRole("article", { name: "Den", exact: true })).toBeVisible();
  await expect(screenBack).toBeHidden();
  await goTo("widgets");
  await expect(tile).toBeVisible();
  await expect(widgetBack).toBeHidden();
});
