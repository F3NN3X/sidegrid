import { readFileSync } from "node:fs";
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

const box = { col: [{ text: "Box" }, { stat: "cpu.load" }] };
const widget = (title, view) => ({ format: 1, title, icon: "cpu", view });
const isNew = { "if-none-match": "*" };

test("a part is shared by two widgets, changed in one place, and each keeps a copy when it is deleted", async ({
  page: studio,
  context,
}) => {
  await pc.ask("PUT", "api/files/widgets/first", widget("First one", { col: [{ text: "Top" }, box] }), isNew);
  await pc.ask("PUT", "api/files/widgets/second", widget("Second one", { col: [{ text: "Here" }] }), isNew);
  const cards = [
    { id: "a", widget: "mine/first", at: [0, 0, 2, 2] },
    { id: "b", widget: "mine/second", at: [2, 0, 2, 2] },
  ];
  const screen = {
    format: 1,
    title: "Desk",
    size: { width: 1200, height: 480 },
    grid: { columns: 4, rows: 2 },
    theme: "sidegrid/classic",
    pages: [{ id: "one", title: "First", cards }],
  };
  await pc.ask("PUT", "api/files/screens/desk", screen, isNew);
  const display = await context.newPage();
  await display.goto(pc.server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  await pc.letIn(code, "Tablet", "mine/desk");
  const [first, second] = ["a", "b"].map((id) => display.locator(`.card[data-card="${id}"]`));
  await expect(first).toContainText("Box");

  await studio.setViewportSize({ width: 1600, height: 940 });
  const open = async (section) => {
    await studio.goto(pc.server.studio(section));
    await giveToken(studio, token);
  };
  const own = async (id) => (await pc.ask("GET", `api/files/widgets/${id}`)).json();
  const there = async (kind) => (await (await pc.ask("GET", `api/files/${kind}`)).json()).files.map(({ id }) => id);
  const tree = studio.getByRole("tree", { name: "Widget parts" });
  const details = studio.getByRole("complementary", { name: "Details" });
  const dialog = studio.getByRole("dialog");

  // Made of a part: the widget shows the same, and its value may be another one elsewhere.
  await open("builder/mine/first");
  await tree
    .getByRole("treeitem", { name: /^Column/ })
    .nth(1)
    .click();
  await details.getByRole("button", { name: "Make shared part…" }).click();
  await dialog.getByLabel("Name").fill("Load tile");
  await dialog.getByRole("checkbox", { name: "Text: “Box”" }).uncheck();
  await dialog.getByRole("button", { name: "Create" }).click();
  await expect.poll(async () => (await own("first")).view.col[1].piece).toBe("load-tile");
  await expect(first).toContainText("Box");
  await expect(first).toContainText("42");

  // In another widget, with another value.
  await open("builder/mine/second");
  await studio.getByRole("navigation").getByRole("button", { name: "Add", exact: true }).click();
  await studio.getByRole("group", { name: "Shared parts" }).getByRole("button", { name: "Load tile" }).click();
  await expect(second).toContainText("Box");
  await expect(second).toContainText("42");
  const { piece, with: given } = (await own("second")).view.col[1];
  expect(piece).toBe("load-tile");
  expect(given).toBeUndefined();

  // Changed in its own place, it is another one in both.
  await details.getByRole("button", { name: "Edit shared part" }).click();
  await expect(studio).toHaveURL(/#builder\/shared\/load-tile\/second$/);
  await tree.getByRole("treeitem", { name: /^Text/ }).first().click();
  await details.getByLabel("Text", { exact: true }).fill("Crate");
  await expect(first).toContainText("Crate");
  await expect(second).toContainText("Crate");

  // Deleted, each widget keeps what it showed. Taken back, they have the shared one again.
  await open("widgets/shared-parts");
  await studio.getByRole("button", { name: "Delete Load tile" }).click();
  await expect(dialog).toContainText("2 widgets use it.");
  await dialog.getByRole("button", { name: "Delete", exact: true }).click();
  await expect.poll(async () => (await own("first")).view.col[1].col?.[0]).toEqual({ text: "Crate" });
  await expect.poll(async () => (await own("second")).view.col[1].col?.[0]).toEqual({ text: "Crate" });
  // It goes last, once each has its copy.
  await expect.poll(() => there("pieces")).toEqual([]);
  await expect(second).toContainText("Crate");
  await studio.getByRole("button", { name: /^Undo/ }).first().click();
  await expect.poll(async () => (await own("first")).view.col[1].piece).toBe("load-tile");
  await expect.poll(async () => (await own("second")).view.col[1].piece).toBe("load-tile");

  // In one of them it becomes parts of its own, and the other one has it still.
  await open("builder/mine/first");
  await tree.getByRole("treeitem", { name: /^Shared part/ }).click();
  await details.getByRole("button", { name: "Turn into normal parts" }).click();
  await expect.poll(async () => (await own("first")).view.col[1]).toEqual({ col: [{ text: "Crate" }, box.col[1]] });
  expect((await own("second")).view.col[1].piece).toBe("load-tile");
  await expect(first).toContainText("Crate");

  // A widget that was changed here and deleted, and its shared part after it, has what it showed when it is back: not what is missing, and
  // not another part that is called the same by now.
  await open("builder/mine/second");
  await tree.getByRole("treeitem", { name: /^Text/ }).first().click();
  await details.getByLabel("Text", { exact: true }).fill("There");
  await expect.poll(async () => (await own("second")).view.col[0].text).toBe("There");
  await open("widgets");
  await studio
    .getByRole("button", { name: /Second one/ })
    .first()
    .click();
  await details.getByRole("button", { name: "Delete" }).click();
  await dialog.getByRole("button", { name: "Delete", exact: true }).click();
  await expect.poll(() => there("widgets")).not.toContain("second");
  await open("widgets/shared-parts");
  await studio.getByRole("button", { name: "Delete Load tile" }).click();
  await dialog.getByRole("button", { name: "Delete", exact: true }).click();
  await expect.poll(() => there("pieces")).toEqual([]);
  const other = { format: 1, title: "Load tile", view: { text: "Another" } };
  await pc.ask("PUT", "api/files/pieces/load-tile", other, isNew);
  await open("widgets");
  await studio.getByRole("button", { name: "Undo delete · Second one" }).click();
  await expect.poll(() => there("widgets")).toContain("second");
  await expect.poll(async () => (await own("second")).view.col[1].col?.[0]).toEqual({ text: "Crate" });
  expect((await own("second")).view.col[0].text).toBe("There");
});
