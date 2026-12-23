import { expect, test } from "@playwright/test";
import { giveToken, ownServer, SAVED } from "./server.mjs";

let server;

test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock");
});

test.afterAll(() => server?.remove());

const card = (id, at) => ({ id, widget: "sidegrid/value", at, title: id, settings: { value: "clock.day" } });
const FIVE = ["one", "two", "three", "four", "five"];
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 1200, height: 480 },
  grid: { columns: 6, rows: 4 },
  theme: "sidegrid/classic",
  pages: [
    {
      id: "main",
      title: "Main",
      cards: [...FIVE.map((id, i) => card(id, [i, i % 2, 1, 1])), { ...card("rest", [5, 3, 1, 1]), locked: true }],
    },
    { id: "music", title: "Music", cards: [card("there", [0, 0, 2, 2])] },
    { id: "full", title: "Full", cards: [card("all", [0, 0, 6, 3]), card("low", [0, 3, 3, 1])] },
  ],
  pinned: [{ id: "rail", edge: "left", size: 64, rail: [{ pages: true }] }],
};

test("five cards go to another page in one go, and one undo brings them back", async ({ page: studio, context }) => {
  const token = await server.start();
  const headers = { Authorization: `Bearer ${token}` };
  const path = new URL("/api/files/screens/desk", server.display()).href;
  const made = await context.request.put(path, { data: screen, headers: { ...headers, "If-None-Match": "*" } });
  expect(made.status(), await made.text()).toBe(201);
  const saved = async () => (await context.request.get(path, { headers })).json();
  const idsOn = async (page) => (await saved()).pages[page].cards.map(({ id }) => id);

  await studio.goto(server.studio("edit/desk/main"));
  await giveToken(studio, token);
  const own = (id) => studio.locator(`button[data-card="${id}"]`);
  await expect(own("one")).toBeVisible();

  // A frame over free ground takes all but the locked one.
  const [first, last] = [await own("one").boundingBox(), await own("rest").boundingBox()];
  await studio.mouse.move(first.x + first.width / 2, first.y + first.height * 1.6);
  await studio.mouse.down();
  await studio.mouse.move(last.x + last.width / 2, first.y + first.height / 2, { steps: 5 });
  await studio.mouse.up();
  const details = studio.getByRole("complementary", { name: "Details" });
  await expect(details.getByRole("heading", { name: "5 widgets" })).toBeVisible();

  // Where not all of them have room is said before anything is changed.
  await own("three").click({ button: "right" });
  await studio.getByRole("menuitem", { name: "Move to page…" }).click();
  await expect(studio.getByRole("menuitem", { name: /^Full/ })).toBeDisabled();
  await expect(studio.getByRole("menuitem", { name: /^Full/ })).toContainText("3 of 5 fit");
  await studio.getByRole("menuitem", { name: "Music" }).click();
  await expect.poll(() => idsOn(1)).toEqual(["there", ...FIVE]);
  expect(await idsOn(0)).toEqual(["rest"]);

  await studio.keyboard.press("Control+z");
  await expect.poll(() => idsOn(1)).toEqual(["there"]);
  expect(await saved()).toEqual({ ...screen, ...SAVED });
  await expect(own("five")).toBeVisible();

  // Asked for on another card while it is open, the keys are the menu's and move no card.
  for (const id of ["three", "one"]) await own(id).click({ button: "right" });
  await expect(studio.getByRole("menuitem", { name: "Duplicate" })).toBeFocused();
  await studio.keyboard.press("ArrowDown");
  await expect(studio.getByRole("menuitem", { name: /^Copy Ctrl/ })).toBeFocused();
  await studio.keyboard.press("Escape");
  expect(await saved()).toEqual({ ...screen, ...SAVED });

  // The locked one stays, also by a key.
  await own("rest").click();
  await studio.keyboard.press("Delete");
  await expect(studio.getByText("rest is locked, so it isn't removed. Ctrl+L unlocks.")).toBeVisible();
  expect(await saved()).toEqual({ ...screen, ...SAVED });
});
