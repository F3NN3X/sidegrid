import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let server;
let token;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  execFileSync("cargo", ["build", "--quiet", "--locked", "-p", "sidegrid-cli"], { stdio: "inherit" });
  server = ownServer("clock");
  token = await server.start();
});

test.afterAll(() => server?.remove());

/** The folder of a new package. */
function made(kind, id) {
  const folder = join(server.folder, "made");
  mkdirSync(folder, { recursive: true });
  execFileSync(join(process.cwd(), "target/debug/sidegrid-cli"), ["new", kind, id], { cwd: folder });
  return join(folder, id);
}

/** What is installed, in one of its three views: grid, list or details. */
async function openInstalled(page, view) {
  await page.addInitScript((kept) => localStorage.setItem("studio.packages.view", kept), view);
  await page.goto(server.studio("marketplace/installed"));
  await giveToken(page, token);
}

/** Chooses a folder to install from. Where it is typed stays open once it is. */
async function lookAt(section, folder) {
  const field = section.getByLabel("Folder of a package");
  if (!(await field.isVisible())) await section.getByRole("button", { name: "From a folder" }).click();
  await field.fill(folder);
  await section.getByRole("button", { name: "Look", exact: true }).click();
}

test("a package is asked about, held when it has code, and goes", async ({ page }) => {
  await openInstalled(page, "details");
  const section = page.locator("section", { has: page.getByRole("heading", { name: "Packages" }) });
  const choose = async (folder) => {
    await lookAt(section, folder);
  };

  await choose(made("plugin", "acme.box"));
  const question = section.getByRole("region", { name: "Install Box" });
  await expect(question).toContainText("not signed");
  const hold = question.getByRole("button", { name: "Hold to install" });
  // A touch is no yes.
  await hold.click();
  await expect(hold).not.toHaveClass(/held/);
  await expect(section.getByRole("row", { name: "Box" })).toBeHidden();
  // A short press of a key isn't one either.
  await hold.press("Enter");
  await hold.press("Space");
  await expect(question.getByRole("status")).toBeEmpty();
  // A screen reader clicks without a pointer: it is asked once more.
  await hold.dispatchEvent("click");
  await expect(question.getByRole("status")).toHaveText("Press again to install");
  await hold.hover();
  await page.mouse.down();
  const row = section.getByRole("row", { name: "Box" });
  await expect(row).toContainText("0.1.0");
  await page.mouse.up();
  await expect(question).toBeHidden();

  const newer = (id) => {
    const folder = join(server.folder, "made", id);
    const manifest = join(folder, "sidegrid.json");
    writeFileSync(manifest, readFileSync(manifest, "utf8").replace("0.1.0", "0.2.0"));
    return folder;
  };
  // Nobody signed it, so a newer one asks again. A screen reader does it with two clicks.
  await choose(newer("acme.box"));
  const newerBox = section.getByRole("region", { name: "Replace Box" });
  await expect(newerBox).toContainText("It asks for nothing new.");
  const replace = newerBox.getByRole("button", { name: "Hold to replace" });
  await replace.dispatchEvent("click");
  await replace.dispatchEvent("click");
  await expect(row).toContainText("0.2.0");

  // One without code that does nothing more goes in as it is.
  await choose(made("widget", "acme.tile"));
  await section.getByRole("region", { name: "Install Tile" }).getByRole("button", { name: "Install" }).click();
  const tile = section.getByRole("row", { name: "Tile" });
  await expect(tile).toContainText("0.1.0");
  await choose(newer("acme.tile"));
  await expect(tile).toContainText("0.2.0");

  await section.getByLabel("Install from a file").setInputFiles({
    name: "a.sidegrid",
    mimeType: "application/octet-stream",
    buffer: Buffer.from("not a package"),
  });
  await expect(section.getByRole("alert")).toContainText("Nothing was installed");

  // Somebody changed it here: it is used after a yes to what it is now.
  const own = join(server.folder, "packages/acme.box/sidegrid.json");
  writeFileSync(own, readFileSync(own, "utf8").replace("0.2.0", "0.2.1"));
  await server.kill();
  // Another start, another token.
  token = await server.start();
  await giveToken(page, token);
  // The page asks every five seconds.
  await expect(row).toContainText("Its files were changed", { timeout: 15_000 });
  // From the grid it is looked at beside the others.
  await section.getByRole("radio", { name: "Grid" }).click();
  const box = section.locator('[data-package="acme.box"]');
  await expect(box).toContainText("Off, files changed");
  await box.click();
  await page.getByRole("complementary", { name: "Details" }).getByRole("button", { name: "Look at it" }).click();
  const use = section
    .getByRole("region", { name: "Use Box as it is now" })
    .getByRole("button", { name: "Hold to use" });
  await use.dispatchEvent("click");
  await use.dispatchEvent("click");
  await expect(box).toContainText("0.2.1");
  await section.getByRole("radio", { name: "Details" }).click();
  await expect(row).toContainText("0.2.1");
  await expect(row).not.toContainText("Its files were changed");

  // What it kept is here when it comes back, and the user says what happens to it.
  const kept = join(server.folder, "state/plugins/acme.box");
  mkdirSync(kept, { recursive: true });
  await row.getByRole("button", { name: "Remove" }).click();
  await row.getByRole("button", { name: "Remove" }).click();
  await expect(row).toBeHidden();
  await choose(join(server.folder, "made/acme.box"));
  await expect(question).toContainText("There is data here from Box by acme.");
  await expect(question.getByLabel("Keep it")).toBeChecked();
  await question.getByLabel("Delete it").check();
  const again = question.getByRole("button", { name: "Hold to install" });
  await again.dispatchEvent("click");
  await again.dispatchEvent("click");
  await expect(row).toContainText("0.2.0");
  expect(existsSync(kept)).toBe(false);
});

test("an update says what another package can do with it", async ({ page }) => {
  await openInstalled(page, "details");
  const section = page.locator("section", { has: page.getByRole("heading", { name: "Packages" }) });
  const choose = async (folder, title) => {
    await lookAt(section, folder);
    return section.getByRole("region", { name: title });
  };
  const change = (file, how) => {
    const doc = JSON.parse(readFileSync(file, "utf8"));
    how(doc);
    writeFileSync(file, JSON.stringify(doc));
  };
  const note = made("widget", "acme.note");
  const widget = join(note, "widgets/note/widget.json");
  change(widget, (doc) => {
    doc.settings = [{ type: "text", id: "text", title: "Text", default: "" }];
    doc.view = { text: "{set.text}" };
  });
  const wall = made("screen", "acme.wall");
  change(join(wall, "sidegrid.json"), (doc) => {
    doc.needs = { packages: { "acme.note": "0.1.0" } };
  });
  change(join(wall, "screens/wall/screen.json"), (doc) => {
    const settings = { text: "https://a.example/x" };
    doc.pages[0].cards = [{ id: "a", widget: "acme.note/note", at: [0, 0, 2, 2], settings }];
  });
  await (await choose(note, "Install Note")).getByRole("button", { name: "Install" }).click();
  await expect(section.getByRole("row", { name: "Note" })).toContainText("0.1.0");
  await (await choose(wall, "Install Wall")).getByRole("button", { name: "Install" }).click();
  await expect(section.getByRole("row", { name: "Wall" })).toContainText("0.1.0");

  change(widget, (doc) => {
    doc.view = { web: "{set.text}" };
  });
  change(join(note, "sidegrid.json"), (doc) => {
    doc.version = "0.2.0";
  });
  const question = await choose(note, "Replace Note");
  await expect(question).toContainText("With this, Wall can also:");
  await expect(question).toContainText("Shows web pages from a.example.");
  await question.getByRole("button", { name: "Replace" }).click();
  await expect(section.getByRole("row", { name: "Note" })).toContainText("0.2.0");
});

test("they are found among many, opened beside the others, and the view stays", async ({ page }) => {
  await page.goto(server.studio("marketplace/installed"));
  await giveToken(page, token);
  const section = page.locator("section", { has: page.getByRole("heading", { name: "Packages" }) });
  for (const [kind, id, title] of [
    ["widget", "acme.alder", "Alder"],
    ["widget", "acme.aspen", "Aspen"],
    ["screen", "acme.azure", "Azure"],
  ]) {
    await lookAt(section, made(kind, id));
    const question = section.getByRole("region", { name: `Install ${title}` });
    await question.getByRole("button", { name: "Install" }).click();
    await expect(section.locator(`[data-package="${id}"]`)).toBeVisible();
  }
  const [alder, aspen, azure] = ["alder", "aspen", "azure"].map((id) => section.locator(`[data-package="acme.${id}"]`));
  const details = page.getByRole("complementary", { name: "Details" });

  // The first time they are pictures, and the kinds say how many there are.
  await expect(section.getByRole("radio", { name: "Grid" })).toBeChecked();
  await section.getByRole("radio", { name: /^Screens \d+$/ }).click();
  await expect(azure).toBeVisible();
  await expect(alder).toBeHidden();
  await section.getByRole("radio", { name: /^All \d+$/ }).click();

  // With the keys: from the search to the first, open it, close it, and go on from there.
  const search = section.getByLabel("Search what is installed");
  await search.fill("acme.aspen");
  await expect(alder).toBeHidden();
  await search.press("ArrowDown");
  await expect(aspen).toBeFocused();
  await search.fill("");
  await aspen.focus();
  await aspen.press("Enter");
  await expect(details.getByRole("heading", { name: "Aspen" })).toBeVisible();
  await expect(aspen).toHaveAttribute("aria-pressed", "true");
  await expect(details.getByRole("button", { name: "Update Aspen" })).toBeVisible();
  await details.getByRole("button", { name: "Close" }).press("Enter");
  await expect(details).toBeHidden();
  await expect(aspen).toBeFocused();

  // The view is there again the next time. An address that asks for one opens it in every view.
  await section.getByRole("radio", { name: "List" }).click();
  await page.goto(server.studio("marketplace/installed/acme.aspen"));
  await page.reload();
  await giveToken(page, token);
  await expect(section.getByRole("radio", { name: "List" })).toBeChecked();
  await expect(aspen).toContainText("0.1.0");

  // When it is removed the details go with it, and the keys go on from the next one.
  await details.getByRole("button", { name: "Remove Aspen" }).press("Enter");
  await details.getByRole("button", { name: "Remove", exact: true }).press("Enter");
  await expect(aspen).toBeHidden();
  await expect(details).toBeHidden();
  await expect(azure).toBeFocused();
  await expect(section.getByText("isn't installed")).toBeHidden();

  // One that is asked for is shown, whatever was looked for before.
  await search.fill("azure");
  await expect(alder).toBeHidden();
  await page.evaluate(() => {
    location.hash = "marketplace/installed/acme.alder";
  });
  await expect(details.getByRole("heading", { name: "Alder" })).toBeVisible();
  await expect(alder).toBeVisible();
  await section.getByRole("radio", { name: "Details" }).click();
  await expect(details).toBeHidden();
  await expect(section.getByRole("row", { name: "Alder" })).toHaveAttribute("aria-current", "true");
});

test("what goes on meanwhile takes nobody away from where they are", async ({ page }) => {
  let updates = { looking: false, current: true, waits: 0, stopped: 0, packages: [], done: [] };
  await page.route("**/api/market-updates", (route) => route.fulfill({ json: updates }));
  const asks = (id) => {
    updates = { ...updates, packages: [{ id, state: "asks", version: "9.0.0", say: "It asks for something first." }] };
  };
  await openInstalled(page, "grid");
  const section = page.locator("section", { has: page.getByRole("heading", { name: "Packages" }) });
  const details = page.getByRole("complementary", { name: "Details" });
  const tile = (id) => section.locator(`[data-package="acme.${id}"]`);
  const search = section.getByLabel("Search what is installed");
  for (const [id, title] of [
    ["fern", "Fern"],
    ["flint", "Flint"],
    ["frost", "Frost"],
  ]) {
    // What is installed is shown, also when something else was looked for.
    if (await search.isVisible()) await search.fill("nothing like that");
    await lookAt(section, made("widget", `acme.${id}`));
    const question = section.getByRole("region", { name: `Install ${title}` });
    await question.getByRole("button", { name: "Install" }).click();
    await expect(tile(id)).toBeVisible();
  }

  // Another order leaves the focus where it is.
  await tile("fern").click();
  await details.getByRole("button", { name: "Close" }).click();
  await expect(tile("fern")).toBeFocused();
  await page.locator("main").focus();
  asks("acme.flint");
  await expect(section.getByRole("list", { name: "Look at these first" })).toContainText("Flint", { timeout: 15_000 });
  await expect(page.locator("main")).toBeFocused();

  // Who chose another one while one is being removed stays with that.
  let go;
  const held = new Promise((done) => {
    go = done;
  });
  await page.route("**/api/packages/acme.frost", async (route) => {
    await held;
    await route.continue();
  });
  await tile("frost").click();
  await details.getByRole("button", { name: "Remove Frost" }).click();
  await details.getByRole("button", { name: "Remove", exact: true }).click();
  await tile("fern").click();
  go();
  await expect(tile("frost")).toBeHidden();
  await expect(details.getByRole("heading", { name: "Fern" })).toBeVisible();

  // A question stays open where it was asked until it is answered.
  await section.getByRole("radio", { name: "Details" }).click();
  const fern = section.getByRole("row", { name: "Fern" });
  await fern.getByRole("button", { name: "Remove Fern" }).click();
  asks("acme.fern");
  await expect(fern).toContainText("Version 9.0.0 is there.", { timeout: 15_000 });
  await expect(fern).toContainText("Remove Fern?");
  await fern.getByRole("button", { name: "Keep" }).click();
  await expect(section.getByRole("table", { name: "Look at these first" })).toContainText("Fern");
});
