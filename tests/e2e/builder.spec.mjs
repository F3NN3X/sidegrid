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

test("a small gauge with a setting of its own is built part by part, and a card on a page chooses that setting", async ({
  page: studio,
  context,
}) => {
  // The least that a widget can be.
  const least = { format: 1, title: "My gauge", icon: "cpu", view: { text: "Text" } };
  await pc.ask("PUT", "api/files/widgets/my-gauge", least, { "if-none-match": "*" });
  const cards = [{ id: "own", widget: "mine/my-gauge", at: [0, 0, 2, 2] }];
  const page = { ...screen, title: "Shelf", pages: [{ id: "one", title: "First", cards }] };
  await pc.ask("PUT", "api/files/screens/shelf", page, { "if-none-match": "*" });
  const display = await context.newPage();
  await display.goto(pc.server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  await pc.letIn(code, "Shelf display", "mine/shelf");
  const shown = display.locator('.card[data-card="own"]');
  await expect(shown).toContainText("Text");

  await studio.setViewportSize({ width: 1600, height: 940 });
  await studio.goto(pc.server.studio("builder/mine/my-gauge/shelf/own"));
  await giveToken(studio, token);
  const own = async () => (await pc.ask("GET", "api/files/widgets/my-gauge")).json();
  const tree = studio.getByRole("tree", { name: "Parts of the widget" });
  const details = studio.getByRole("complementary", { name: "Details" });
  const line = (name) => tree.getByRole("treeitem", { name });

  // A gauge under the text, and an icon under that.
  const addPart = async (name) => {
    await studio.getByRole("navigation").getByRole("button", { name: "Add", exact: true }).click();
    await studio.getByRole("group", { name: "Kinds of parts" }).getByRole("button", { name }).click();
  };
  await addPart(/^Gauge/);
  await expect(line(/^Gauge/)).toHaveAttribute("aria-selected", "true");
  await addPart(/^Icon/);
  await expect
    .poll(async () => (await own()).view.col?.map((one) => Object.keys(one)[0]))
    .toEqual(["text", "gauge", "symbol"]);
  await expect(shown.locator('[data-part="number"]').first()).toBeVisible();

  // The icon is dragged to the right side of the text, and the line says so before it is let go.
  const middle = async (at) => {
    const box = await studio.locator(`main [data-size-of="page"] [data-at="${at}"]`).first().boundingBox();
    return { ...box, x: box.x + box.width / 2, y: box.y + box.height / 2 };
  };
  const [icon, text] = [await middle("view/col/2"), await middle("view/col/0")];
  await studio.mouse.move(icon.x, icon.y);
  await studio.mouse.down();
  await studio.mouse.move(icon.x + 9, icon.y - 9);
  await studio.mouse.move(text.x + text.width / 2 - 2, text.y, { steps: 4 });
  await expect(studio.getByText("Right of Text")).toBeVisible();
  await studio.mouse.up();
  await expect
    .poll(async () => (await own()).view.col?.[0])
    .toMatchObject({ row: [{ text: "Text" }, { symbol: "cpu" }] });
  // With the keys out of the row again, and away.
  await line(/^Icon/).focus();
  await studio.keyboard.press("Alt+ArrowLeft");
  await expect.poll(async () => (await own()).view.col?.length).toBe(3);
  await studio.keyboard.press("Delete");
  await expect(line(/^Icon/)).toHaveCount(0);
  for (let i = 0; i < 3; i++) await studio.getByRole("button", { name: "Undo (Ctrl+Z)" }).click();
  await expect
    .poll(async () => (await own()).view.col?.map((one) => Object.keys(one)[0]))
    .toEqual(["text", "gauge", "symbol"]);

  // Another window puts something before it all while the icon is dragged: it goes where the line is by then, and both stay.
  const from = await middle("view/col/2");
  await studio.mouse.move(from.x, from.y);
  await studio.mouse.down();
  await studio.mouse.move(from.x + 9, from.y - 9);
  const answer = await pc.ask("GET", "api/files/widgets/my-gauge");
  const theirs = await answer.json();
  theirs.view.col.unshift({ text: "Theirs" });
  await pc.ask("PUT", "api/files/widgets/my-gauge", theirs, { "if-match": answer.headers.get("etag") });
  await expect(line(/^Text Theirs/)).toBeVisible();
  await expect(studio.locator('main [data-size-of="page"]').getByText("Theirs")).toBeVisible();
  const to = await middle("view/col/1");
  await studio.mouse.move(to.x + to.width / 2 - 2, to.y, { steps: 4 });
  await expect(studio.getByText("Right of Text")).toBeVisible();
  await studio.mouse.up();
  await expect
    .poll(async () => (await own()).view.col)
    .toMatchObject([{ text: "Theirs" }, { row: [{ text: "Text" }, { symbol: "cpu" }] }, { gauge: "cpu.load" }]);

  // Each card chooses the value of the gauge.
  await line(/^Gauge/).click();
  await details.getByRole("button", { name: "Let each card choose this: Value" }).click();
  await expect
    .poll(async () => (await own()).settings?.[0])
    .toMatchObject({ type: "value", title: "Gauge: value", default: "cpu.load" });
  await expect(shown).toContainText("42");

  // On the page it is one of the card's settings.
  await studio.goto(pc.server.studio("edit/shelf"));
  await giveToken(studio, token);
  await studio.locator('button[data-card="own"]').click();
  await details.getByLabel("Gauge: value").click();
  await studio.keyboard.type("gpu.load");
  await studio.getByRole("option").first().click();
  await expect(shown).toContainText("71");

  // What the card chose is said before the setting goes, and goes with it.
  await studio.goto(pc.server.studio("builder/mine/my-gauge/shelf/own"));
  await giveToken(studio, token);
  await details.getByRole("button", { name: "Remove Gauge: value" }).click();
  await expect(studio.getByRole("dialog")).toContainText("Shelf (First)");
  await studio.getByRole("dialog").getByRole("button", { name: "Delete it" }).click();
  await expect(shown).toContainText("42");
  expect((await own()).settings).toBeUndefined();
  const [left] = (await (await pc.ask("GET", "api/files/screens/shelf")).json()).pages[0].cards;
  expect(left.settings).toBeUndefined();
});
