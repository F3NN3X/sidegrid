import { expect, test } from "@playwright/test";
import { giveToken, ownServer, SAVED } from "./server.mjs";

let server;
test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock");
});
test.afterAll(() => server?.remove());

const page = (id, title, more) => ({ id, title, cards: [], ...more });
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 1200, height: 480 },
  grid: { columns: 6, rows: 4 },
  theme: "sidegrid/classic",
  pages: [
    page("main", "Main"),
    page("lab", "Homelab"),
    page("nas", "Storage", { rail: false }),
    page("vms", "Servers"),
  ],
  pinned: [{ id: "rail", edge: "left", size: 64, rail: [{ pages: true }] }],
};

test("a page pulled onto another one is in a group with it, with keys there, and one undo takes both back", async ({
  page: studio,
  context,
}) => {
  const token = await server.start();
  const headers = { Authorization: `Bearer ${token}` };
  const path = new URL("/api/files/screens/desk", server.display()).href;
  const made = await context.request.put(path, { data: screen, headers: { ...headers, "If-None-Match": "*" } });
  expect(made.status(), await made.text()).toBe(201);
  const saved = async () => (await context.request.get(path, { headers })).json();
  const pages = async () => (await saved()).pages.map(({ id, under }) => (under ? `${under}/${id}` : id));

  await studio.goto(server.studio("edit/desk/main"));
  await giveToken(studio, token);
  const nav = studio.getByRole("navigation", { name: "Screen pages" });
  const tab = (name) => nav.getByRole("button", { name, exact: true });
  const pull = async (from, to, at = 0.5) => {
    await tab(from).hover();
    await studio.mouse.down();
    const { x, y, width, height } = await tab(to).boundingBox();
    await studio.mouse.move(x + width * at, y + height / 2, { steps: 5 });
  };
  await expect(tab("Main")).toBeVisible();

  // Given up, nothing is done.
  await pull("Storage", "Homelab");
  await expect(nav).toContainText("Create group with Homelab");
  await studio.keyboard.press("Escape");
  await studio.mouse.up();
  await expect(nav).not.toContainText("Create group with Homelab");
  expect(await saved()).toEqual({ ...screen, ...SAVED });

  await pull("Storage", "Homelab");
  await studio.mouse.up();
  const group = nav.getByRole("group", { name: "Group Homelab, 2 pages" });
  await expect(group.getByRole("button")).toHaveText(["Homelab", "Storage"]);
  const note = studio.getByRole("region", { name: "Group buttons" });
  await expect.poll(pages).toEqual(["main", "lab", "lab/nas", "vms"]);
  const { pages: now, pinned } = await saved();
  expect(now[2].rail).toBeUndefined();
  expect(pinned[1]).toMatchObject({ edge: "right", rail: [{ pages: true, which: "together" }] });
  // They are there on the page, which went to the group for that.
  await expect(studio.locator(`[data-pinned-card="${pinned[1].id}"]`)).toBeVisible();

  await studio.keyboard.press("Control+z");
  await expect.poll(saved).toEqual({ ...screen, ...SAVED });

  // Out of the group again, from the menu.
  await pull("Storage", "Homelab");
  await studio.mouse.up();
  await tab("Storage").click({ button: "right" });
  await studio.getByRole("menuitem", { name: "Remove from group" }).click();
  for (let i = 0; i < 2; i++) await studio.keyboard.press("Control+z");
  await expect.poll(saved).toEqual({ ...screen, ...SAVED });

  // Several at once from the menu, and without keys. Those don't come again with the next page.
  await tab("Homelab").click({ button: "right" });
  await studio.getByRole("menuitem", { name: "Add to group…" }).click();
  const dialog = studio.getByRole("dialog", { name: "Add to group" });
  await dialog.getByRole("checkbox", { name: "Storage" }).check();
  await dialog.getByRole("button", { name: "Create group" }).click();
  await note.getByRole("radio", { name: "No buttons" }).click();
  await note.getByRole("button", { name: "Close" }).click();
  await pull("Servers", "Homelab");
  await studio.mouse.up();
  await expect.poll(pages).toEqual(["main", "lab", "lab/nas", "lab/vms"]);
  await expect(note).toBeHidden();
  expect((await saved()).pinned).toMatchObject([{ id: "rail" }, { off: true }]);

  // Out of it again: in the panel of the group, and by pulling.
  await tab("Homelab").click();
  const details = studio.getByRole("complementary", { name: "Details" });
  await details.getByRole("button", { name: "Remove from group Storage" }).click();
  await expect.poll(pages).toEqual(["main", "lab", "lab/vms", "nas"]);
  await pull("Servers", "Main", 0.1);
  await studio.mouse.up();
  await expect.poll(pages).toEqual(["vms", "main", "lab", "nas"]);
  await expect(nav.getByRole("group", { name: /^Group / })).toHaveCount(0);
});

test("a page is made while the picker is open, and what is added next goes on it", async ({
  page: studio,
  context,
}) => {
  await server.kill();
  const token = await server.start();
  const headers = { Authorization: `Bearer ${token}` };
  const path = new URL("/api/files/screens/more", server.display()).href;
  const data = { ...screen, title: "More", pages: [page("main", "Main")], pinned: [] };
  const made = await context.request.put(path, { data, headers: { ...headers, "If-None-Match": "*" } });
  expect(made.status(), await made.text()).toBe(201);
  const cards = async () => {
    const { pages } = await (await context.request.get(path, { headers })).json();
    return pages.map((one) => one.cards.length);
  };

  await studio.goto(server.studio("edit/more/main"));
  await giveToken(studio, token);
  const button = (name) => studio.getByRole("button", { name, exact: true });
  // The list of the page was open: it is narrower than the picker, and must not take its place under the press.
  await button("Page contents").click();
  await button("Add").click();
  const search = studio.getByLabel("Search the widgets");
  await search.fill("clock");
  await button("New page").click();
  await expect.poll(cards).toEqual([0, 0]);
  await expect(search).toHaveValue("clock");
  await search.press("Enter");
  await expect.poll(cards).toEqual([0, 1]);

  // That closes it, and so does a press on the canvas. Then the list is there again.
  const contents = studio.getByRole("region", { name: "On the page" });
  await expect(contents).toBeVisible();
  await button("Add").click();
  await expect(contents).toBeHidden();
  await expect(search).toBeVisible();
  await studio.getByRole("button", { name: /^Clock, \d+ by \d+ cells$/ }).click();
  await expect(search).toBeHidden();
  await expect(contents).toBeVisible();

  // The list that was closed opens at the first press after the canvas closed the picker.
  await button("Page contents").click();
  await expect(contents).toBeHidden();
  await button("Add").click();
  await studio.getByRole("button", { name: /^Clock, \d+ by \d+ cells$/ }).click();
  await expect(search).toBeHidden();
  await button("Page contents").click();
  await expect(contents).toBeVisible();
});
