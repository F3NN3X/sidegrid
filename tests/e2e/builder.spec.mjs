import { cpSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { madeUpPc } from "./made-up.mjs";
import { giveToken, SAVED, savedText } from "./server.mjs";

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
  const tree = studio.getByRole("tree", { name: "Widget parts" });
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
  // So the browser asks before the page is loaded again, and with a no it stays.
  const asked = studio.waitForEvent("dialog");
  const reload = studio.evaluate(() => location.reload());
  const question = await asked;
  expect(question.type()).toBe("beforeunload");
  await question.dismiss();
  await reload;
  await expect(studio.locator('main [data-size-of="large"]')).toContainText("My engine");
  await studio.getByRole("button", { name: "Save a copy" }).click();
  await studio.getByLabel("Name").fill("Engine");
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
  expect(JSON.parse(text)).toEqual({ ...usual, ...SAVED, title: "Engine" });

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
  await page.getByLabel("Short description").fill("The box as I like it.");
  await page.keyboard.press("Control+s");
  await expect(page.getByRole("dialog")).toContainText("Keep Everything installed to continue receiving data");
  await page.getByRole("dialog").getByLabel("Name").fill("My box");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/#builder\/mine\/my-box$/);
  const own = await (await pc.ask("GET", "api/files/widgets/my-box")).json();
  const was = JSON.parse(readFileSync(join(EVERYTHING, "widgets/plugged/widget.json"), "utf8"));
  expect(own).toEqual({
    ...was,
    ...SAVED,
    title: "My box",
    about: "The box as I like it.",
    source: "pkg.f3nn3x.everything",
  });
});

test("a small gauge with a setting of its own is built part by part, and a card on a page chooses that setting", async ({
  page: studio,
  context,
}) => {
  // The least that a widget can be.
  const least = { format: 1, title: "My parts", icon: "cpu", view: { text: "Text" } };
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
  const tree = studio.getByRole("tree", { name: "Widget parts" });
  const details = studio.getByRole("complementary", { name: "Details" });
  const line = (name) => tree.getByRole("treeitem", { name });

  // A gauge under the text, and an icon under that.
  const addPart = async (name) => {
    await studio.getByRole("navigation").getByRole("button", { name: "Add", exact: true }).click();
    await studio.getByRole("group", { name: "Part types" }).getByRole("button", { name }).click();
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
  await details.getByRole("button", { name: "Customise per card: Value" }).click();
  await expect
    .poll(async () => (await own()).settings?.[0])
    .toMatchObject({ type: "value", title: "Value", default: "cpu.load" });
  await expect(shown).toContainText("42");

  // On the page it is one of the card's settings.
  await studio.goto(pc.server.studio("edit/shelf"));
  await giveToken(studio, token);
  await studio.locator('button[data-card="own"]').click();
  await details.getByRole("button", { name: "Value", exact: true }).click();
  await studio.keyboard.type("gpu.load");
  await studio.getByRole("option").first().click();
  await expect(shown).toContainText("71");

  // What the card chose is said before the setting goes, and goes with it.
  await studio.goto(pc.server.studio("builder/mine/my-gauge/shelf/own"));
  await giveToken(studio, token);
  await details.getByRole("button", { name: "Remove Value" }).click();
  await expect(studio.getByRole("dialog")).toContainText("Shelf (First)");
  await studio.getByRole("dialog").getByRole("button", { name: "Delete setting" }).click();
  await expect(shown).toContainText("42");
  // The page shows it before it is saved.
  await expect.poll(async () => (await own()).settings).toBeUndefined();
  const shelf = async () => (await (await pc.ask("GET", "api/files/screens/shelf")).json()).pages[0].cards;
  await expect.poll(async () => (await shelf())[0].settings).toBeUndefined();
});

test("a gauge is made from nothing, put on a page, and its card chooses what it shows; its file is changed as text", async ({
  page: studio,
  context,
}) => {
  await pc.ask(
    "PUT",
    "api/files/screens/wall",
    { ...screen, title: "Wall", pages: [{ id: "one", title: "First", cards: [] }] },
    { "if-none-match": "*" },
  );
  const display = await context.newPage();
  await display.goto(pc.server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  await pc.letIn(code, "Wall display", "mine/wall");

  await studio.setViewportSize({ width: 1600, height: 940 });
  await studio.goto(pc.server.studio("widgets"));
  await giveToken(studio, token);
  await studio.getByRole("button", { name: "New widget" }).click();
  await studio.getByRole("textbox", { name: "Name" }).fill("Engine room");
  await studio.getByRole("radio", { name: /^A gauge with a graph/ }).check();
  expect((await (await pc.ask("GET", "api/files/widgets")).json()).files.map(({ id }) => id)).not.toContain(
    "engine-room",
  );
  await studio.keyboard.press("Enter");
  await expect(studio).toHaveURL(/#builder\/mine\/engine-room$/);
  await expect(studio.locator("main figure")).toHaveCount(3);
  await expect(studio.locator("figcaption[data-too-small]")).toHaveCount(0);
  const own = async () => (await pc.ask("GET", "api/files/widgets/engine-room")).json();

  // A setting of its own.
  const details = studio.getByRole("complementary", { name: "Details" });
  await studio.getByRole("treeitem", { name: /^Gauge/ }).click();
  await details.getByRole("button", { name: "Customise per card: Value" }).click();
  await expect.poll(async () => (await own()).settings?.[0]?.title).toBe("Value");

  // On a page, and there the card chooses it.
  await studio.goto(pc.server.studio("widgets/open/mine%2Fengine-room"));
  await giveToken(studio, token);
  await details.getByRole("button", { name: "Add to page" }).click();
  await studio.getByRole("dialog").getByLabel("Screen").selectOption({ label: "Wall" });
  await studio.getByRole("list", { name: "Pages" }).getByRole("button", { name: /First/ }).click();
  const shown = display.locator(".card");
  await expect(shown).toContainText("Engine room");
  await expect(shown).toContainText("42");
  await studio.locator("button[data-card]").first().click();
  await details.getByRole("button", { name: "Value", exact: true }).click();
  await studio.keyboard.type("gpu.load");
  await studio.getByRole("option").first().click();
  await expect(shown).toContainText("71");

  // Its file: what can't be read isn't saved, and stays when the user goes away and comes back.
  await studio.goto(pc.server.studio("builder/mine/engine-room"));
  await giveToken(studio, token);
  await studio.getByRole("button", { name: "Text view" }).click();
  const file = studio.getByRole("textbox", { name: "Widget file" });
  const before = await own();
  const text = await file.inputValue();
  expect(JSON.parse(text)).toEqual(before);
  // Taken back while it is looked at for saving: there is nothing left to save, and it is looked at no more.
  const [checks, go] = [[], Promise.withResolvers()];
  await studio.route("**/api/check/widgets/**", async (route) => {
    checks.push(route.request().postData());
    await go.promise;
    await route.continue();
  });
  await file.press("Control+End");
  await studio.keyboard.type(" ");
  await studio.keyboard.press("Control+s");
  await expect.poll(() => checks.length).toBeGreaterThan(0);
  await studio.keyboard.press("Backspace");
  expect(await file.inputValue()).toBe(text);
  go.resolve();
  await studio.waitForTimeout(1500);
  expect(checks.filter((one) => !one)).toEqual([]);
  await studio.unroute("**/api/check/widgets/**");
  await file.fill(text.replace('"title": "Engine room",', '"title": "Boiler"'));
  await expect(studio.getByRole("list", { name: "Mistakes" })).toContainText("Line 5");
  await studio.keyboard.press("Control+s");
  await studio.getByRole("button", { name: "Widgets", exact: true }).first().click();
  await studio.getByRole("button", { name: "Leave without saving", exact: true }).click();
  await expect(studio.getByRole("button", { name: "New widget" })).toBeVisible();
  await studio.goBack();
  await expect(studio.getByRole("note").filter({ hasText: "haven't been saved" })).toBeVisible();
  // Another window changes something else meanwhile.
  const { headers } = await pc.ask("GET", "api/files/widgets/engine-room");
  await pc.ask(
    "PUT",
    "api/files/widgets/engine-room",
    { ...before, about: "Theirs" },
    { "if-match": headers.get("etag") },
  );
  await studio.getByRole("button", { name: "View file" }).click();
  await expect(studio.getByText("The file changed here or in another window")).toBeVisible();
  expect(await file.inputValue()).toContain('"title": "Boiler"');
  expect(await own()).toEqual({ ...before, about: "Theirs" });
  // Put right, it goes in beside that, and is one step to undo.
  await file.fill((await file.inputValue()).replace('"title": "Boiler"', '"title": "Boiler",'));
  await studio.keyboard.press("Control+s");
  await expect.poll(own).toEqual({ ...before, title: "Boiler", about: "Theirs" });
  await expect(file).toHaveValue(/"about": "Theirs"/);
  await studio.getByRole("button", { name: "Undo (Ctrl+Z)" }).click();
  await expect.poll(own).toEqual({ ...before, about: "Theirs" });
  // The same place, changed by somebody else: nothing is done before the user says which one it is.
  await file.fill((await file.inputValue()).replace('"about": "Theirs"', '"about": "Mine"'));
  const answer = await pc.ask("GET", "api/files/widgets/engine-room");
  await pc.ask(
    "PUT",
    "api/files/widgets/engine-room",
    { ...before, about: "Others", icon: "gpu" },
    { "if-match": answer.headers.get("etag") },
  );
  await expect(studio.getByText("The file changed here or in another window")).toBeVisible();
  await studio.keyboard.press("Control+s");
  await studio.getByRole("button", { name: "Overwrite" }).click();
  // Only that place: what else they changed stays.
  await expect.poll(own).toEqual({ ...before, about: "Mine", icon: "gpu" });
});

test("the script of a widget is changed as text, only when it can be read, and undone", async ({ page: studio }) => {
  const folder = join(pc.server.folder, "mine/widgets/drawn");
  mkdirSync(folder, { recursive: true });
  const first = 'export const view = () => ({ text: "First" });\n';
  writeFileSync(join(folder, "view.js"), first);
  const doc = { format: 1, title: "Drawn", icon: "cpu", script: "view.js", reads: ["cpu.load"] };
  await pc.ask("PUT", "api/files/widgets/drawn", doc, { "if-none-match": "*" });
  await studio.setViewportSize({ width: 1600, height: 940 });
  await studio.goto(pc.server.studio("builder/mine/drawn"));
  await giveToken(studio, token);
  const shown = studio.locator('main [data-size-of="page"]');
  await expect(shown).toContainText("First");
  await studio.keyboard.press("Control+e");
  const file = studio.getByLabel("Widget script");
  await expect(file).toHaveValue(first);
  await expect(studio.getByRole("region", { name: "Read permissions" })).toContainText("cpu.load");
  const saved = () => savedText(folder, "view.js");
  await file.fill(`\n${first.replace("});", "}")}`);
  await expect(studio.getByRole("list", { name: "Mistakes" })).toContainText(/Line [23]/);
  await studio.keyboard.press("Control+s");
  await file.fill(first.replace("First", "Second"));
  expect(saved()).toBe(first);
  await studio.keyboard.press("Control+s");
  await expect(shown).toContainText("Second");
  expect(saved()).toBe(first.replace("First", "Second"));
  await studio.getByRole("button", { name: "Undo (Ctrl+Z)" }).click();
  await expect(shown).toContainText("First");
  expect(saved()).toBe(first);

  // It is saved while nobody looks at the text any more: that isn't typed again when the script is another one by then.
  let go;
  const isClosed = new Promise((done) => {
    go = done;
  });
  await studio.route("**/widgets/drawn/script", async (route) => {
    if (route.request().method() === "PUT") await isClosed;
    await route.continue();
  });
  await file.fill(first.replace("First", "Third"));
  await studio.keyboard.press("Control+s");
  const status = studio.getByRole("status", { name: "Save options" });
  await expect(status).toHaveText("Saving");
  await studio.keyboard.press("Control+e");
  await expect(file).toBeHidden();
  go();
  await expect(shown).toContainText("Third");
  await expect(status).toHaveText("Saved");
  writeFileSync(join(folder, "view.js"), first.replace("First", "Fourth"));
  await expect(shown).toContainText("Fourth");
  await studio.keyboard.press("Control+e");
  await expect(file).toHaveValue(first.replace("First", "Fourth"));
});
