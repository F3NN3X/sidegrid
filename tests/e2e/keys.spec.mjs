// The studio without a mouse: nothing here is pressed with a pointer.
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

/** Presses a key until this has the focus. */
async function goTo(page, target, key = "Tab") {
  await expect(target).toBeVisible();
  for (let i = 0; i < 80; i++) {
    if (await target.evaluate((node) => node === document.activeElement)) return;
    await page.keyboard.press(key);
  }
  throw new Error(`the keys never lead to ${target}`);
}

/** Whether a line is really drawn round this. */
const hasLine = (target) =>
  target.evaluate((node) => {
    const { outlineStyle, outlineWidth } = getComputedStyle(node);
    return outlineStyle !== "none" && Number.parseFloat(outlineWidth) > 0;
  });

test("a screen is made, and a widget put on it, moved, set and removed, by keys", async ({ page }) => {
  await page.goto(server.studio("screens"));
  await giveToken(page, token);
  const button = (name) => page.getByRole("button", { name, exact: true });
  const press = async (target) => {
    await goTo(page, target);
    await page.keyboard.press("Enter");
  };
  const main = async () => {
    const headers = { Authorization: `Bearer ${token}` };
    const answer = await fetch(new URL("/api/files/screens/hall", server.display()), { headers });
    return answer.ok ? (await answer.json()).pages[0].cards : undefined;
  };

  await press(button("New screen").first());
  await expect(page.getByRole("dialog").getByLabel("Name")).toBeFocused();
  await page.keyboard.press("Control+a");
  await page.keyboard.type("Hall");
  await press(button("Create screen"));
  await expect.poll(main).toEqual([]);

  await press(button("Add"));
  await expect(page.getByLabel("Search the widgets")).toBeFocused();
  await page.keyboard.type("clock");
  await expect(page.getByRole("region", { name: "Search results" })).toBeVisible();
  await page.keyboard.press("Enter");
  const clock = page.getByRole("button", { name: /^Clock, \d+ by \d+ cells$/ });
  await expect(clock).toBeFocused();
  await expect.poll(async () => (await main())?.length).toBe(1);
  const [before] = await main();
  await page.keyboard.press("ArrowRight");
  await expect.poll(async () => (await main())[0].at[0]).toBe(before.at[0] + 1);

  // From the card into its settings and through them, and then to all that the canvas has besides.
  const seconds = page.getByRole("switch", { name: "Seconds" });
  await goTo(page, seconds);
  const isOn = await seconds.isChecked();
  await page.keyboard.press("Space");
  await expect(seconds).toBeChecked({ checked: !isOn });
  await goTo(page, button("Add"));
  // Part by part, back to the middle, where nothing has the focus and so the chosen card is what is meant.
  // The pointer was used last, so only F6 itself can bring the line back.
  await page.mouse.move(2, 2);
  await page.evaluate(() => document.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })));
  await goTo(page, page.getByRole("main"), "F6");
  expect(await hasLine(page.getByRole("main"))).toBe(true);
  await page.keyboard.press("Delete");
  await expect.poll(main).toEqual([]);
  await page.keyboard.press("Control+z");
  await expect.poll(async () => (await main())?.length).toBe(1);

  // One step back from a switch: to the card, with nothing chosen any more.
  await goTo(page, clock);
  await page.keyboard.press("Enter");
  await goTo(page, seconds);
  await page.keyboard.press("Escape");
  await expect(seconds).toHaveCount(0);
  await expect(clock).toBeFocused();
});

test("the focus comes back after a dialog, a menu and a row that was removed", async ({ page }) => {
  const pages = ["One", "Two"].map((title) => ({ id: title.toLowerCase(), title, cards: [] }));
  const rules = ["one", "two", "one"].map((on, i) => ({ id: `r${i}`, when: "clock.day", page: on }));
  const put = await page.request.put(new URL("/api/files/screens/ruled", server.display()).href, {
    headers: { Authorization: `Bearer ${token}`, "If-None-Match": "*" },
    data: {
      ...{ format: 1, title: "Ruled", size: { width: 800, height: 480 }, grid: { columns: 4, rows: 4 } },
      ...{ theme: "sidegrid/classic", pages, rules },
    },
  });
  expect(put.status(), await put.text()).toBe(201);
  await page.goto(server.studio("screens"));
  await giveToken(page, token);

  const make = page.getByRole("button", { name: "New screen" }).first();
  await goTo(page, make);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog", { name: "New screen" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(make).toBeFocused();

  const more = page.getByRole("button", { name: "More options for Ruled" });
  await goTo(page, more);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("menuitem", { name: "Edit" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toHaveCount(0);
  await expect(more).toBeFocused();

  await page.goto(server.studio("rules/pages/ruled"));
  await giveToken(page, token);
  const remove = page.getByRole("button", { name: "Delete rule 1" });
  await goTo(page, remove);
  await page.keyboard.press("Enter");
  await expect(page.locator("[data-rule]")).toHaveCount(2);
  await expect(page.locator("[data-rule=r1] :focus")).toHaveCount(1);
});
