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
  const nav = studio.getByRole("navigation", { name: "Pages of the screen" });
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
  await expect(nav).toContainText("Make a group with Homelab");
  await studio.keyboard.press("Escape");
  await studio.mouse.up();
  await expect(nav).not.toContainText("Make a group with Homelab");
  expect(await saved()).toEqual({ ...screen, ...SAVED });

  await pull("Storage", "Homelab");
  await studio.mouse.up();
  const group = nav.getByRole("group", { name: "Group Homelab, 2 pages" });
  await expect(group.getByRole("button")).toHaveText(["Homelab", "Storage"]);
  const note = studio.getByRole("region", { name: "Keys of the group" });
  await expect(note.getByRole("radio", { name: "Right" })).toBeChecked();
  await expect.poll(pages).toEqual(["main", "lab", "lab/nas", "vms"]);
  const { pages: now, pinned } = await saved();
  expect(now[2].rail).toBeUndefined();
  expect(pinned[1]).toMatchObject({ edge: "right", rail: [{ pages: true, which: "together" }] });
  // They are there on the page, which went to the group for that.
  await expect(studio.locator(`[data-pinned-card="${pinned[1].id}"]`)).toBeVisible();

  await studio.keyboard.press("Control+z");
  await expect(note).toBeHidden();
  await expect.poll(saved).toEqual({ ...screen, ...SAVED });

  // The note is about what is so now: out of the group again, it goes.
  await pull("Storage", "Homelab");
  await studio.mouse.up();
  await expect(note).toContainText("Storage is in the group Homelab now.");
  await tab("Storage").click({ button: "right" });
  await studio.getByRole("menuitem", { name: "Take out of the group" }).click();
  await expect(note).toBeHidden();
  for (let i = 0; i < 2; i++) await studio.keyboard.press("Control+z");
  await expect.poll(saved).toEqual({ ...screen, ...SAVED });

  // Several at once from the menu, and without keys. Those don't come again with the next page.
  await tab("Homelab").click({ button: "right" });
  await studio.getByRole("menuitem", { name: "Put in a group…" }).click();
  const dialog = studio.getByRole("dialog", { name: "Put in a group" });
  await dialog.getByRole("checkbox", { name: "Storage" }).check();
  await dialog.getByRole("button", { name: "Make the group" }).click();
  await note.getByRole("radio", { name: "No keys" }).click();
  await note.getByRole("button", { name: "Close" }).click();
  await pull("Servers", "Homelab");
  await studio.mouse.up();
  await expect.poll(pages).toEqual(["main", "lab", "lab/nas", "lab/vms"]);
  await expect(note).toBeHidden();
  expect((await saved()).pinned).toMatchObject([{ id: "rail" }, { off: true }]);

  // Out of it again: in the panel of the group, and by pulling.
  await tab("Homelab").click();
  const details = studio.getByRole("complementary", { name: "Details" });
  await details.getByRole("button", { name: "Take out Storage" }).click();
  await expect.poll(pages).toEqual(["main", "lab", "lab/vms", "nas"]);
  await pull("Servers", "Main", 0.1);
  await studio.mouse.up();
  await expect.poll(pages).toEqual(["vms", "main", "lab", "nas"]);
  await expect(nav.getByRole("group", { name: /^Group / })).toHaveCount(0);

  // The same is found by search.
  await studio.keyboard.press("Control+k");
  await studio.getByRole("combobox", { name: /^Search for/ }).fill("Put this page in a group");
  await studio.getByRole("option", { name: /^Put this page in a group/ }).click();
  await expect(dialog).toBeVisible();
});
