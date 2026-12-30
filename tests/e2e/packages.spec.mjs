import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { programOf } from "../../tools/programs.mjs";
import { giveToken, ownServer } from "./server.mjs";

let cli;
let server;
let token;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  cli = programOf("sidegrid-cli");
  server = ownServer("clock");
  token = await server.start();
});

test.afterAll(() => server?.remove());

/** The folder of a new package. */
function made(kind, id) {
  const folder = join(server.folder, "made");
  mkdirSync(folder, { recursive: true });
  execFileSync(cli, ["new", kind, id], { cwd: folder });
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
  const field = section.getByLabel("Package folder");
  if (!(await field.isVisible())) await section.getByRole("button", { name: "Install from folder…" }).click();
  await field.fill(folder);
  await section.getByRole("button", { name: "Review", exact: true }).click();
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
  const newerBox = section.getByRole("region", { name: "Update Box" });
  await expect(newerBox).toContainText("No new permissions requested.");
  const replace = newerBox.getByRole("button", { name: "Hold to update" });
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
  await expect(section.getByRole("alert")).toContainText("Nothing installed");

  // Somebody changed it here: it is used after a yes to what it is now.
  const own = join(server.folder, "packages/acme.box/sidegrid.json");
  writeFileSync(own, readFileSync(own, "utf8").replace("0.2.0", "0.2.1"));
  await server.kill();
  // Another start, another token.
  token = await server.start();
  await giveToken(page, token);
  // The page asks every five seconds.
  await expect(row).toContainText("files changed", { timeout: 15_000 });
  // From the grid it is looked at beside the others.
  await section.getByRole("radio", { name: "Grid" }).click();
  const box = section.locator('[data-package="acme.box"]');
  await expect(box).toContainText("Disabled · modified");
  await box.click();
  await page.getByRole("complementary", { name: "Details" }).getByRole("button", { name: "Review" }).click();
  const use = section
    .getByRole("region", { name: "Use Box as it is now" })
    .getByRole("button", { name: "Hold to use" });
  await use.dispatchEvent("click");
  await use.dispatchEvent("click");
  await expect(box).toContainText("0.2.1");
  await section.getByRole("radio", { name: "Details" }).click();
  await expect(row).toContainText("0.2.1");
  await expect(row).not.toContainText("files changed");

  // What it kept is here when it comes back, and the user says what happens to it.
  const kept = join(server.folder, "state/plugins/acme.box");
  mkdirSync(kept, { recursive: true });
  await row.getByRole("button", { name: "Remove" }).click();
  await row.getByRole("button", { name: "Remove" }).click();
  await expect(row).toBeHidden();
  await choose(join(server.folder, "made/acme.box"));
  await expect(question).toContainText("There is data here from Box by acme.");
  await expect(question.getByLabel("Keep data")).toBeChecked();
  await question.getByLabel("Delete data").check();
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
  const question = await choose(note, "Update Note");
  await expect(question).toContainText("With this, Wall can also:");
  await expect(question).toContainText("Shows web pages from a.example.");
  await question.getByRole("button", { name: "Update" }).click();
  await expect(section.getByRole("row", { name: "Note" })).toContainText("0.2.0");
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
  const search = section.getByLabel("Search installed packages");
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
  await expect(section.getByRole("list", { name: "Needs attention" })).toContainText("Flint", { timeout: 15_000 });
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
  await expect(fern).toContainText("Version 9.0.0 available.", { timeout: 15_000 });
  await expect(fern).toContainText("Remove Fern?");
  await fern.getByRole("button", { name: "Keep" }).click();
  await expect(section.getByRole("table", { name: "Needs attention" })).toContainText("Fern");
});
