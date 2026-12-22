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

test("a picture is added, says where it is used before it goes, and comes back", async ({ page }) => {
  await page.goto(server.studio("library"));
  await giveToken(page, token);
  await expect(page.getByRole("button", { name: "Add files" }).first()).toBeEnabled();
  // Its name says something else than what it is. It is kept as WebP.
  // It is right for every size asked for here, so the second time the same is made from it.
  const picture = await page.screenshot({ clip: { x: 0, y: 0, width: 600, height: 300 } });
  await page.getByLabel("Files to add").setInputFiles([
    { name: "Été.jpg", mimeType: "image/jpeg", buffer: picture },
    { name: "notes.png", mimeType: "image/png", buffer: Buffer.from("not a picture") },
  ]);
  await expect(page.getByRole("alert")).toContainText("notes.png");
  const tile = page.getByRole("list", { name: "All files" }).getByRole("button", { name: "ete.webp" });
  await expect(tile).toContainText("Not used");
  // It is really drawn, not only listed.
  await expect
    .poll(() => tile.locator("img").evaluate((image) => image.complete && image.naturalWidth))
    .toBeGreaterThan(1);

  const headers = { Authorization: `Bearer ${token}`, "If-None-Match": "*" };
  const data = {
    format: 1,
    title: "Desk",
    size: { width: 800, height: 480 },
    grid: { columns: 4, rows: 2 },
    theme: "sidegrid/classic",
    pages: [{ id: "main", title: "First", cards: [], background: { picture: "mine/ete.webp" } }],
  };
  const { origin } = new URL(server.display());
  const saved = await page.request.put(`${origin}/api/files/screens/desk`, { headers, data });
  expect(saved.ok(), await saved.text()).toBe(true);
  await expect(tile).toContainText("1 place");

  // With the keys: Escape closes the question and nothing else.
  await tile.press("Enter");
  await tile.press("Delete");
  const question = page.getByRole("dialog", { name: "Delete ete.webp?" });
  await expect(question).toContainText("DeskFirst");
  await page.keyboard.press("Escape");
  await expect(question).toBeHidden();
  await expect(tile).toHaveAttribute("aria-pressed", "true");
  await expect(tile).toBeFocused();

  await tile.press("Delete");
  await question.getByRole("button", { name: "Delete" }).click();
  await expect(tile).toBeHidden();
  const back = page.getByRole("button", { name: "Take it back" });
  await back.click();
  await expect(tile).toContainText("1 place");

  // Added again it is the same one, and there is nothing to take back any more.
  await tile.press("Enter");
  await tile.press("Delete");
  await question.getByRole("button", { name: "Delete" }).press("Enter");
  await expect(back).toBeVisible();
  await expect(tile).toBeHidden();
  await page.getByLabel("Files to add").setInputFiles({ name: "Other.png", mimeType: "", buffer: picture });
  await expect(tile).toContainText("1 place");
  await expect(back).toBeHidden();
});

test("the keys go on beside what they deleted", async ({ page }) => {
  await page.goto(server.studio("library"));
  await giveToken(page, token);
  await expect(page.getByRole("button", { name: "Add files" }).first()).toBeEnabled();
  const icon = (name, side) => ({
    name,
    mimeType: "",
    buffer: Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><path d="M0 0h${side}v9z"/></svg>`),
  });
  await page
    .getByLabel("Files to add")
    .setInputFiles([icon("key-a.svg", 1), icon("key-b.svg", 2), icon("key-c.svg", 3)]);
  const tile = (name) => page.locator(`li[data-name="key-${name}.svg"]`).getByRole("button");
  await expect(tile("c")).toBeVisible();
  const search = page.getByLabel("Search the library");
  await search.fill("key-");
  const names = await page.locator("li[data-name]").evaluateAll((all) => all.map((one) => one.dataset.name));
  const [first, second, third] = names.map((name) => tile(name.slice(4, 5)));
  await second.press("Enter");
  for (const [now, then] of [
    [second, third],
    [third, first],
    [first, search],
  ]) {
    if (now !== second) await now.press("Enter");
    await now.press("Delete");
    await expect(now).toBeHidden();
    await expect(then).toBeFocused();
  }
});
