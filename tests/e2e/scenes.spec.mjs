import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let server;

test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock");
});

test.afterAll(() => server?.remove());

const card = { id: "scenes", widget: "sidegrid/scenes", at: [0, 0, 4, 2], settings: { scenes: [] } };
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
  const change = async (path, doc) => {
    const read = await context.request.fetch(new URL(path, server.display()).href, {
      headers: { Authorization: `Bearer ${token}` },
    });
    await api("PUT", path, doc, { "If-Match": read.headers().etag });
  };
  await api("PUT", "/api/files/screens/desk", screen, { "If-None-Match": "*" });
  const display = await context.newPage();
  await display.goto(server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  await api("POST", "/api/displays/pair", { code, title: "Tablet", screen: "mine/desk" });
  await expect(display.getByText("No scenes chosen")).toBeVisible();

  await page.goto(server.studio("rules/scenes"));
  await giveToken(page, token);
  await page.getByRole("button", { name: "New scene" }).click();
  await page.getByRole("button", { name: "Choose action" }).click();
  await page.getByRole("menuitem", { name: "Go to a page" }).click();
  await page.getByLabel("Page", { exact: true }).selectOption({ label: "Film (Desk)" });
  await expect.poll(async () => (await api("GET", "/api/files/scenes")).scenes[0]?.steps.length).toBe(1);
  const scenes = await api("GET", "/api/files/scenes");
  const [{ id }] = scenes.scenes;
  const shows = structuredClone(screen);
  shows.pages[0].cards[0].settings.scenes = [id];
  shows.pages[1].cards = [{ ...shows.pages[0].cards[0], id: "again" }];
  await change("/api/files/screens/desk", shows);
  await expect(page.getByText("Used on: Desk, page Main; Desk, page Film.")).toBeVisible();
  await page.getByRole("button", { name: "Try it" }).click();
  // It is for real, so it says first what it does.
  await expect(page.getByRole("dialog").getByRole("listitem")).toHaveText(["Opens Film (Desk)"]);
  await page.getByRole("button", { name: "Run", exact: true }).click();
  await expect(display.locator('.stage[data-page="film"]')).toBeVisible();
  await expect(page.getByRole("status").filter({ hasText: /Done|Ready/ })).toBeVisible();

  // What it changed goes back, from the display and from here. Then there is nothing more to go back to.
  const back = page.getByRole("button", { name: "Back", exact: true });
  await expect(back).toBeVisible();
  const onDisplay = display.getByRole("button", { name: "back" });
  // The page is there before a run or going back is over, and Back is gone as soon as that begins. Until it is over nothing else can be done
  // with the scene, and the server only answers then.
  const isOver = (from, command) =>
    from.waitForResponse((answer) => answer.ok() && !!answer.request().postData()?.includes(command));
  const isBack = isOver(display, "scenes.back");
  await onDisplay.click();
  await expect(display.locator('.stage[data-page="main"]')).toBeVisible();
  await isBack;
  await expect(onDisplay).toHaveCount(0);
  await expect(back).toHaveCount(0);
  await page.getByRole("button", { name: "Try it" }).click();
  await page.getByRole("button", { name: "Run", exact: true }).click();
  await expect(display.locator('.stage[data-page="film"]')).toBeVisible();
  const isBackHere = isOver(page, "scenes.back");
  await back.click();
  await expect(display.locator('.stage[data-page="main"]')).toBeVisible();
  await isBackHere;
  await expect(back).toHaveCount(0);

  // While it runs, a press on it is for stopping it.
  const press = async () => {
    await expect(display.getByText("New scene")).toBeVisible();
    await expect(display.getByText(/Step 1 of 1|Going back…/)).toHaveCount(0);
    await display.getByText("New scene").click();
  };
  const { displays } = await api("GET", "/api/displays");
  const wasPressed = isOver(display, "scenes.run");
  await press();
  await expect(display.locator('.stage[data-page="film"]')).toBeVisible();
  await wasPressed;

  // What was confirmed is what is run: changed by another window in between, it is asked again.
  const [other] = structuredClone(scenes.scenes);
  other.steps[0].do.page = "main";
  const changesFirst = async (route) => {
    await change("/api/files/scenes", { ...scenes, scenes: [other] });
    await route.continue();
  };
  await page.route("**/api/do*", changesFirst, { times: 1 });
  await page.getByRole("button", { name: "Try it" }).click();
  await page.getByRole("button", { name: "Run", exact: true }).click();
  await expect(page.getByRole("dialog").getByRole("alert")).toContainText("Your scenes changed");
  await expect(page.getByRole("dialog").getByRole("listitem")).toHaveText(["Opens Main (Desk)"]);
  await expect(display.locator('.stage[data-page="film"]')).toBeVisible();
  const wasRun = isOver(page, "scenes.run");
  await page.getByRole("button", { name: "Run", exact: true }).click();
  await expect(display.locator('.stage[data-page="main"]')).toBeVisible();
  await wasRun;

  // One that runs is stopped where it was begun.
  scenes.scenes[0].steps = [{ do: { do: "screen.next" }, wait: 60 }];
  await change("/api/files/scenes", scenes);
  await api("POST", `/api/do?display=${displays[0].id}`, { do: "screen.next" });
  await press();
  await expect(display.getByText("Step 1 of 1")).toBeVisible();
  await expect(page.getByRole("button", { name: "Stop", exact: true })).toBeVisible();
  await display.getByText("New scene").click();
  await display.getByText("Stop", { exact: true }).click();
  await expect(display.getByText("Step 1 of 1")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Try it" })).toBeVisible();
});
