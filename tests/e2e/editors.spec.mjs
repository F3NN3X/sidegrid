import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { chromium, expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let server;
/** A browser for which this PC has a name, as it has for another one: over http that is no safe place, so less of the browser is there. */
let elsewhere;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  server = ownServer("clock");
  elsewhere = await chromium.launch({ args: ["--host-resolver-rules=MAP gaming-pc 127.0.0.1"] });
});

test.afterAll(async () => {
  await elsewhere?.close();
  await server?.remove();
});

const card = (id, widget, at) => ({ id, widget: `sidegrid/${widget}`, at });
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 1280, height: 480 },
  grid: { columns: 4, rows: 2 },
  theme: "sidegrid/classic",
  pages: [
    { id: "one", title: "First", cards: [card("clock", "clock", [0, 0, 2, 2]), card("next", "agenda", [2, 0, 2, 2])] },
  ],
};

test("another PC is let in by its code, edits, and is out at once", async ({ page }) => {
  const settings = { format: 1, network: { names: ["gaming-pc"] } };
  writeFileSync(join(server.folder, "state/settings.json"), JSON.stringify(settings));
  const token = await server.start();
  const { origin, port } = new URL(server.display());
  const headers = { Authorization: `Bearer ${token}` };
  const read = async (path) => (await page.request.get(origin + path, { headers })).json();
  const put = async (path, data) => {
    const etag = (await page.request.get(origin + path, { headers })).headers().etag;
    const which = etag ? { "If-Match": etag } : { "If-None-Match": "*" };
    expect((await page.request.put(origin + path, { headers: { ...headers, ...which }, data })).ok()).toBe(true);
  };
  const letEdit = (edit) => put("/api/files/settings", { ...settings, network: { ...settings.network, edit } });
  await put("/api/files/screens/desk", screen);

  const other = await elsewhere.newPage({ viewport: { width: 1500, height: 900 } });
  const faults = [];
  other.on("pageerror", (error) => faults.push(String(error)));
  const studio = `http://gaming-pc:${port}/studio`;
  expect((await other.goto(studio)).status()).toBe(403);

  // Switched on where the settings are.
  await page.goto(`http://studio.localhost:${port}/studio/?window=settings#network`);
  await giveToken(page, token);
  await page
    .getByRole("group", { name: "Allow editing from other PCs" })
    .getByRole("checkbox")
    .or(page.getByRole("group", { name: "Allow editing from other PCs" }).getByRole("switch"))
    .check();
  await expect.poll(async () => (await read("/api/files/settings")).network.edit).toBe(true);
  // The server reads its settings again a moment after they are in the file.
  await expect.poll(async () => (await other.goto(studio)).status()).toBe(200);
  expect(await other.evaluate(() => isSecureContext)).toBe(false);
  const code = other.getByLabel("Code");
  await expect(code).toHaveText(/^[A-Z]{6}$/);
  const letIn = async () => {
    const typed = await code.textContent();
    await page.goto(server.studio("screens"));
    await giveToken(page, token);
    await page.getByRole("button", { name: "Add a display" }).click();
    await page.getByRole("menuitem", { name: "A browser or another device" }).click();
    await page.getByLabel("Code").fill(typed);
    await page.getByLabel("Device type").selectOption({ label: "PC with editing access" });
    await page.getByLabel("Name").fill("Laptop");
    await page.getByRole("button", { name: "Pair" }).click();
    await expect(page.getByRole("button", { name: "Revoke access for Laptop" })).toBeVisible();
  };
  await letIn();
  const sections = other.getByRole("navigation", { name: "Sections" }).getByRole("button");
  await expect(sections).toHaveCount(6);
  const names = await sections.evaluateAll((all) => all.map((one) => one.getAttribute("aria-label")));
  expect(names).toEqual(["Screens", "Edit", "Theme", "Widgets", "Library", "Help"]);
  // Its key is in no address, and what leads to the rest says where that is done.
  expect(other.url()).toBe(`${studio}/#screens`);
  const only = other.getByText("This can only be done on the PC that runs Sidegrid.").first();
  for (const place of ["marketplace", "rules", "sources/connections", "first-run"]) {
    await other.goto(`${studio}/#${place}`);
    await expect(only).toBeVisible();
  }
  await other.goto(`${studio}/#screens`);
  await expect(other.getByRole("button", { name: "Add a display" })).toHaveCount(0);
  await other.keyboard.press("Control+,");
  await expect(only).toBeVisible();

  // Both look at one page. What one does is there for the other, who is told.
  await other.goto(`${studio}/#edit/desk`);
  await page.goto(server.studio("edit/desk"));
  await giveToken(page, token);
  const nameOf = (where) => where.getByRole("complementary", { name: "Details" }).getByLabel("Name");
  await expect(nameOf(page)).toHaveValue("First");
  await nameOf(other).fill("Mine now");
  await nameOf(other).press("Enter");
  await expect(nameOf(page)).toHaveValue("Mine now");
  await expect.poll(async () => (await read("/api/files/screens/desk")).pages[0].title).toBe("Mine now");

  // Switched off while something is typed: nothing of it gets to the server, and nothing is lost.
  await letEdit(false);
  await expect(other.getByRole("heading", { name: "Remote editing disabled" })).toBeVisible();
  await letEdit(true);
  await expect(other.getByRole("heading", { name: "Remote editing disabled" })).toHaveCount(0);
  await expect(nameOf(other)).toHaveValue("Mine now");

  await other.route("**/api/files/screens/desk", (route) => route.abort());
  await nameOf(other).fill("Typed before");
  await nameOf(other).press("Enter");
  await page.goto(server.studio("screens"));
  await giveToken(page, token);
  await page.getByRole("button", { name: "Revoke access for Laptop" }).click();
  await expect(other.getByRole("heading", { name: "Editing access revoked" })).toBeVisible();
  await other.unroute("**/api/files/screens/desk");
  expect((await read("/api/files/screens/desk")).pages[0].title).toBe("Mine now");
  await letIn();
  await expect.poll(async () => (await read("/api/files/screens/desk")).pages[0].title).toBe("Typed before");

  const phone = await elsewhere.newContext({ userAgent: "Mozilla/5.0 (Linux; Android 15) Mobile Safari/537.36" });
  const small = await phone.newPage();
  await small.goto(studio);
  await expect(small.getByRole("link", { name: "Show a screen here" })).toBeVisible();
  expect(faults).toEqual([]);
});
