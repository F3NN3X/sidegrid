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
  await expect(studio.getByRole("banner").getByText("Saved, live")).toBeVisible();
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

  // A page is filled: one is added, moved with the pointer, and made larger with the keys. The display has each when it is let go.
  const shown = (name, across, down) => studio.getByRole("button", { name: `${name}, ${across} by ${down} cells` });
  const cards = () => display.locator(".card:not([data-pinned])");
  const placeOf = async (of) => {
    const { x, y } = await of.boundingBox();
    return [Math.round(x), Math.round(y)];
  };
  await studio.getByRole("button", { name: "Add", exact: true }).click();
  await studio.getByLabel("Search the widgets").fill("clock");
  await studio.keyboard.press("Enter");
  const clock = shown("Clock", 2, 1);
  await expect(clock).toBeFocused();
  await expect(cards()).toHaveCount(2);
  const [was, wasThere] = [await placeOf(clock), await placeOf(cards().last())];
  const box = await clock.boundingBox();
  await clock.hover();
  await studio.mouse.down();
  await studio.mouse.move(box.x + box.width / 2, box.y + box.height * 1.6, { steps: 4 });
  // It isn't there before it is let go, and Escape gives it up.
  await studio.keyboard.press("Escape");
  await studio.mouse.up();
  expect(await placeOf(clock)).toEqual(was);
  await clock.hover();
  await studio.mouse.down();
  await studio.mouse.move(box.x + box.width / 2, box.y + box.height * 1.6, { steps: 4 });
  await studio.mouse.up();
  await expect.poll(() => placeOf(clock)).not.toEqual(was);
  await expect.poll(() => placeOf(cards().last())).not.toEqual(wasThere);
  await studio.keyboard.press("Shift+ArrowRight");
  await expect(shown("Clock", 3, 1)).toBeVisible();
  await studio.keyboard.press("Control+z");
  await expect(clock).toBeVisible();
  await studio.keyboard.press("Control+z");
  await expect.poll(() => placeOf(clock)).toEqual(was);
  await expect.poll(() => placeOf(cards().last())).toEqual(wasThere);
  await studio.keyboard.press("Control+z");
  await expect(cards()).toHaveCount(1);

  // A value becomes a gauge: it is found, dragged onto the page, and its look is chosen from pictures. Each is one step to undo.
  await studio.keyboard.press("/");
  await studio.getByRole("radio", { name: "Values" }).click();
  await studio.getByLabel("Search the values").fill("far the week");
  await studio.getByRole("option").first().hover();
  await studio.mouse.down();
  const first = await studio.locator("[data-card]").first().boundingBox();
  await studio.mouse.move(first.x + first.width * 2.5, first.y + first.height / 2, { steps: 4 });
  await studio.mouse.up();
  await expect(cards()).toHaveCount(2);
  await expect(cards().last()).toContainText("%");
  await details.getByRole("radio", { name: "Gauge", exact: true }).click();
  await expect(display.locator(".gauge")).toBeVisible();
  await studio.keyboard.press("Control+z");
  await expect(display.locator(".gauge")).toBeHidden();
  await studio.keyboard.press("Control+z");
  await expect(cards()).toHaveCount(1);
  expect(await saved()).toEqual(before);

  // What is undone on another page is shown.
  await rename("Second", "Later");
  await pages.getByRole("button", { name: "Morning" }).click();
  // On a busy PC the key comes before the page, and then it is for the one before it.
  await expect(pages.getByRole("button", { name: "Morning" })).toHaveAttribute("aria-current", "page");
  await studio.keyboard.press("Control+z");
  await expect(pages.getByRole("button", { name: "Second" })).toHaveAttribute("aria-current", "page");
  await pages.getByRole("button", { name: "Morning" }).click();

  await server.kill();
  await expect(studio.getByRole("banner").getByText("The server is gone")).toBeVisible({ timeout: 15_000 });
  await rename("Second", "Evening");
  token = await server.start();
  await giveToken(studio, token);
  await expect(onDisplay("Evening")).toBeVisible({ timeout: 15_000 });
  await expect(studio.getByRole("banner").getByText("Saved, live")).toBeVisible({ timeout: 15_000 });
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
  await studio.getByRole("menuitem", { name: "A browser or another device" }).click();
  await studio.getByLabel("Code").fill(code);
  await studio.getByLabel("Name").fill("Panel");
  await studio.getByRole("button", { name: "Let in" }).click();
  await expect(studio.getByRole("article", { name: "Panel" })).toBeVisible();

  // What a new one is to be made from goes while the dialog is open: that is said, and no empty one is made instead.
  const template = (method, more, body) => {
    const headers = { Authorization: `Bearer ${token}`, ...more };
    return context.request.fetch(new URL("/api/files/screens/old", server.display()).href, {
      method,
      headers,
      data: body,
    });
  };
  const old = { format: 1, title: "Old", size: { width: 600, height: 1024 }, grid: { columns: 1, rows: 1 } };
  const pages = [{ id: "main", title: "Main", cards: [] }];
  const doc = { ...old, theme: "sidegrid/classic", template: true, pages };
  const put = await template("PUT", { "If-None-Match": "*" }, doc);
  expect(put.ok()).toBe(true);
  await studio.getByRole("button", { name: "New screen" }).click();
  await studio.getByRole("radio", { name: "Old" }).check();
  expect((await template("DELETE", { "If-Match": put.headers().etag })).ok()).toBe(true);
  await expect(studio.getByRole("dialog")).toContainText("What you chose isn't there any more");
  await expect(studio.getByRole("button", { name: "Make it" })).toBeDisabled();
  await studio.getByRole("radio", { name: "Empty" }).check();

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

test("what a tap on a card does is chosen, and only a display does it", async ({ page: studio, context }) => {
  await server.kill();
  const token = await server.start();
  const api = (method, path, more = {}) =>
    context.request.fetch(new URL(path, server.display()).href, {
      ...more,
      method,
      headers: { Authorization: `Bearer ${token}`, ...more.headers },
    });
  const made = await api("PUT", "/api/files/screens/touch", {
    data: { ...screen, title: "Touch", pinned: [] },
    headers: { "If-None-Match": "*" },
  });
  expect(made.status(), await made.text()).toBe(201);
  const display = await context.newPage();
  await display.goto(server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  const letIn = await api("POST", "/api/displays/pair", { data: { code, title: "Touch", screen: "mine/touch" } });
  expect(letIn.ok(), await letIn.text()).toBe(true);
  const onPage = (id) => display.locator(`.stage[data-page="${id}"]`);
  await expect(onPage("one")).toBeVisible();

  const sent = [];
  studio.on("request", (request) => request.method() !== "GET" && sent.push(new URL(request.url()).pathname));
  await studio.goto(server.studio("edit/touch/one"));
  await giveToken(studio, token);
  await studio.getByRole("button", { name: /1 by 1 cells$/ }).click();
  const details = studio.getByRole("complementary", { name: "Details" });
  await details.locator("summary", { hasText: "Tap, hold and swipe" }).click();
  const add = details.getByRole("button", { name: "Choose what it does" }).first();
  await add.focus();
  await studio.keyboard.press("Enter");
  await studio.getByRole("menuitem", { name: "Go to a page" }).focus();
  await studio.keyboard.press("Enter");
  await details.getByRole("combobox", { name: "Page", exact: true }).selectOption({ label: "Second" });
  const cardNow = async () => (await (await api("GET", "/api/files/screens/touch")).json()).pages[0].cards[0];
  await expect.poll(cardNow).toEqual({ ...card, tap: { page: "two" } });

  // Escape closes the list and nothing else, and the keys are where they were.
  await add.click();
  await studio.getByRole("menuitem", { name: "Do something" }).click();
  const search = studio.getByRole("combobox", { name: "Search what can be done" });
  await expect(search).toBeFocused();
  await studio.keyboard.press("Escape");
  await expect(search).toBeHidden();
  await expect(add).toBeFocused();
  await add.click();
  await studio.getByRole("menuitem", { name: "Do something" }).click();
  await search.fill("start a timer");
  await studio.keyboard.press("Enter");
  await details.getByRole("textbox", { name: "Minutes" }).fill("5");
  await studio.keyboard.press("Enter");
  const hold = { do: "timer.start", with: { minutes: 5 } };
  await expect.poll(cardNow).toEqual({ ...card, tap: { page: "two" }, hold });
  expect(sent.filter((path) => !/^\/api\/(files|live)\//.test(path))).toEqual([]);

  // A card that is changed under a finger lets go of it, and nothing on the display says that it has the hold. It hears of all in turn, so
  // once it shows a name that came after that, it has both.
  const file = await api("GET", "/api/files/screens/touch");
  const doc = await file.json();
  doc.pages[0].cards[0].title = "Press here";
  const named = await api("PUT", "/api/files/screens/touch", {
    data: doc,
    headers: { "If-Match": file.headers().etag },
  });
  expect(named.ok(), await named.text()).toBe(true);
  await expect(display.getByText("Press here")).toBeVisible();
  await expect(onPage("one")).toBeVisible();
  await display.locator(".card").first().click();
  await expect(onPage("two")).toBeVisible();
});

test("the studio stands still while it lies under other windows, and goes on after", async ({ page: studio }) => {
  await server.kill();
  await server.start();
  await studio.goto(server.studio("edit"));
  await expect(studio.locator("#app > *").first()).toBeVisible();
  const says = (is) => studio.evaluate((is) => dispatchEvent(new CustomEvent("sidegrid-rest", { detail: is })), is);
  const now = () => studio.evaluate(() => [document.hidden, getComputedStyle(document.body).animationPlayState]);
  expect(await now()).toEqual([false, "running"]);
  await says(true);
  expect(await now()).toEqual([true, "paused"]);
  // A frame that is asked for meanwhile comes when it goes on, and one that was taken back never does.
  await studio.evaluate(() => {
    window.came = [];
    requestAnimationFrame(() => came.push("one"));
    cancelAnimationFrame(requestAnimationFrame(() => came.push("other")));
  });
  // Pictures are drawn meanwhile, and it isn't in them.
  await studio.screenshot();
  await studio.screenshot();
  expect(await studio.evaluate(() => came)).toEqual([]);
  await says(false);
  expect(await now()).toEqual([false, "running"]);
  await expect.poll(() => studio.evaluate(() => came)).toEqual(["one"]);
  // Whoever uses it wakes it, also when nobody says that it is seen again.
  const uses = [
    () => studio.mouse.move(200, 200),
    () => studio.keyboard.press("Shift"),
    () => studio.evaluate(() => dispatchEvent(new FocusEvent("focus"))),
  ];
  for (const use of uses) {
    await says(true);
    expect(await now()).toEqual([true, "paused"]);
    await use();
    expect(await now()).toEqual([false, "running"]);
  }
});
