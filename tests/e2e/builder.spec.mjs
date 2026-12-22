import { cpSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { madeUpPc } from "./made-up.mjs";
import { giveToken } from "./server.mjs";

let pc;
let token;
test.beforeAll(async () => {
  test.setTimeout(600_000);
  pc = await madeUpPc();
  await pc.start();
  token = JSON.parse(readFileSync(join(pc.server.folder, "state/run.json"), "utf8")).token;
});
test.afterAll(() => pc?.remove());

const screen = {
  format: 1,
  title: "Desk",
  size: { width: 1200, height: 480 },
  grid: { columns: 4, rows: 2 },
  theme: "sidegrid/classic",
  pages: [{ id: "one", title: "First", cards: [{ id: "cpu", widget: "sidegrid/cpu", at: [0, 0, 2, 2] }] }],
};

test("a part of Sidegrid's widget is changed, saved as one's own, and is on the page it was opened from", async ({
  page: studio,
  context,
}) => {
  await pc.ask("PUT", "api/files/screens/desk", screen, { "if-none-match": "*" });
  const display = await context.newPage();
  await display.goto(pc.server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  await pc.letIn(code, "Tablet", "mine/desk");
  const shown = display.locator('.card[data-card="cpu"]');
  await expect(shown).toContainText("CPU");

  await studio.setViewportSize({ width: 1600, height: 940 });
  const saves = [];
  studio.on("request", (one) => one.method() !== "GET" && /files\/widgets/.test(one.url()) && saves.push(one.url()));
  await studio.goto(pc.server.studio("builder/sidegrid/cpu/desk/cpu"));
  await giveToken(studio, token);
  const tree = studio.getByRole("tree", { name: "Parts of the widget" });
  const details = studio.getByRole("complementary", { name: "Details" });
  await expect(studio.locator("main figure")).toHaveCount(3);

  // A press on the widget chooses the part under it, and a press again what that lies in.
  const heading = studio.locator('main [data-size-of="page"] [data-part="heading"]').first();
  const { x, y, width, height } = await heading.boundingBox();
  const press = () => studio.mouse.click(x + width / 2, y + height / 2);
  await press();
  await expect(details.getByRole("heading", { name: "Title line" })).toBeVisible();
  await press();
  await expect(details.getByRole("heading", { name: "Column" })).toBeVisible();
  await studio.keyboard.press("Escape");
  await expect(tree.locator('[aria-selected="true"]')).toHaveCount(0);

  await tree
    .getByRole("treeitem", { name: /^Title line/ })
    .first()
    .click();
  await details.getByLabel("Title", { exact: true }).fill("My engine");
  await expect(studio.locator('main [data-size-of="large"]')).toContainText("My engine");
  // Nothing of it is anywhere else before it is saved.
  expect(saves).toEqual([]);
  await expect(shown).not.toContainText("My engine");
  await studio.getByRole("button", { name: "Save as your own" }).click();
  await studio.getByLabel("Its name").fill("Engine");
  await studio.keyboard.press("Enter");
  await expect(studio).toHaveURL(/#builder\/mine\/engine\/desk\/cpu$/);
  await expect(shown).toContainText("My engine");
  const own = async () => (await pc.ask("GET", "api/files/widgets/engine")).json();
  const usual = JSON.parse(readFileSync("builtin/widgets/cpu/widget.json", "utf8"));
  const text = JSON.stringify(await own());
  expect(text).toContain("My engine");
  // All else is as it was. The server writes the fields of a copy in its own order.
  const line = usual.view.col.find((one) => "heading" in one);
  line.heading = "My engine";
  expect(JSON.parse(text)).toEqual({ ...usual, title: "Engine" });

  // From now on it is saved as it is changed, after it was said where it is.
  await expect(studio.getByRole("note")).toContainText("Desk (First)");
  await tree
    .getByRole("treeitem", { name: /^Title line/ })
    .first()
    .click();
  await details.getByLabel("Title", { exact: true }).fill("Motor");
  await expect(shown).toContainText("Motor");
  await studio.getByRole("button", { name: "Undo (Ctrl+Z)" }).click();
  await expect(shown).toContainText("My engine");
  await expect.poll(async () => JSON.stringify(await own())).toBe(text);
});

const EVERYTHING = "crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.everything";

test("a widget of a package is saved as one's own, and goes on reading the plugin it is from", async ({ page }) => {
  // Without what the server of the tests of the formats has and this one hasn't.
  const folder = join(pc.server.folder, "made/f3nn3x.everything");
  cpSync(EVERYTHING, folder, { recursive: true, filter: (from) => !/widgets.(all|drawn)|screens/.test(from) });
  const { needs: _, ...manifest } = JSON.parse(readFileSync(join(folder, "sidegrid.json"), "utf8"));
  writeFileSync(join(folder, "sidegrid.json"), JSON.stringify(manifest));
  const { offer } = await (await pc.ask("POST", "api/package-folder", { folder })).json();
  await pc.ask("POST", `api/package-offers/${offer}`, { yes: true });

  await page.goto(pc.server.studio("builder/f3nn3x.everything/plugged"));
  await giveToken(page, token);
  await page.getByLabel("What it shows, in a sentence").fill("The box as I like it.");
  await page.keyboard.press("Control+s");
  await expect(page.getByRole("dialog")).toContainText("the values of Everything, so that has to stay installed");
  await page.getByLabel("Its name").fill("My box");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/#builder\/mine\/my-box$/);
  const own = await (await pc.ask("GET", "api/files/widgets/my-box")).json();
  const was = JSON.parse(readFileSync(join(EVERYTHING, "widgets/plugged/widget.json"), "utf8"));
  expect(own).toEqual({ ...was, title: "My box", about: "The box as I like it.", source: "pkg.f3nn3x.everything" });
});
