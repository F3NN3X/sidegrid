import { readFileSync } from "node:fs";
import { createServer } from "node:net";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { THIS } from "../../tools/release/names.mjs";
import { freePort, listen } from "./listen.mjs";
import { madeUpPc } from "./made-up.mjs";
import { giveToken } from "./server.mjs";

let pc;
/** Another program at a port. */
const other = createServer();

test.beforeAll(async () => {
  test.setTimeout(600_000);
  pc = await madeUpPc();
  await listen(other);
});

test.afterAll(async () => {
  other.close();
  await pc?.remove();
});

const card = (id, widget, at, settings) => ({ id, widget, at, settings });
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 800, height: 480 },
  grid: { columns: 4, rows: 2 },
  theme: "sidegrid/classic",
  pages: [
    {
      id: "one",
      title: "First",
      cards: [
        card("heat", "sidegrid/value", [0, 0, 2, 1], { value: "cpu.temp" }),
        card("time", "sidegrid/clock", [2, 0, 2, 1]),
        card("month", "sidegrid/month", [0, 1, 4, 1]),
      ],
    },
  ],
};

test("a unit reaches a display at once, and the server goes to another port with everybody who is there", async ({
  page: display,
  context,
}) => {
  await pc.start();
  // Another one after each move.
  const tokenNow = () => JSON.parse(readFileSync(join(pc.server.folder, "state/run.json"), "utf8")).token;
  const token = tokenNow();
  await pc.ask("PUT", "api/files/screens/desk", screen, { "if-none-match": "*" });
  await display.goto(pc.server.display());
  const code = display.getByRole("heading", { name: /^[A-Z]{6}$/ });
  await pc.letIn(await code.textContent(), "Desk", "mine/desk");
  const stage = display.locator(".stage");
  await expect(stage).toContainText(/61\s*°C/);

  const settings = await context.newPage();
  // As in the app: only there a page takes along what the browser keeps.
  await settings.addInitScript("window.__TAURI_INTERNALS__ = { invoke: async () => {} }");
  await settings.goto(pc.server.studio("units").replace("/studio/", "/studio/?window=settings"));
  await giveToken(settings, token);
  await settings.getByRole("radio", { name: "°F" }).click();
  await expect(stage).toContainText(/142\s*°F/);
  await settings.getByRole("radio", { name: "12 hours" }).click();
  await expect(stage).toContainText(/\d\s*[ap]m/i);
  await settings.getByRole("button", { name: "Undo" }).click();
  await expect(stage).not.toContainText(/\d\s*[ap]m/i);

  // Found by typing, wherever the keys are.
  await settings.keyboard.type("port number");
  await settings.keyboard.press("Enter");
  const row = settings.getByRole("group", { name: "Port" });
  await expect(row).toBeFocused();
  const field = row.getByRole("textbox");
  await field.fill(String(other.address().port));
  await field.press("Enter");
  await row.getByRole("button", { name: "Move to port" }).click();
  await expect(row.getByRole("alert")).toContainText("is in use");
  // The usual one is what the server says. What it means is there as long as something is chosen, and the window stays without it.
  await row.getByRole("button", { name: "Reset Port" }).click();
  await expect(field).toHaveValue(String(THIS.port));
  await row.getByRole("button", { name: "Cancel" }).click();
  await expect(row.getByRole("button", { name: "Cancel" })).toBeHidden();
  await expect(field).toHaveValue(new URL(settings.url()).port);
  const port = await freePort();
  await field.fill(String(port));
  await field.press("Enter");
  const before = Number(new URL(settings.url()).port);
  await settings.evaluate(() => localStorage.setItem("studio.kept", "yes"));
  await row.getByRole("button", { name: `Move to port ${port}` }).click();

  await settings.waitForURL(`http://studio.localhost:${port}/studio/?window=settings#network`);
  await giveToken(settings, tokenNow());
  await expect(settings.getByText(`Running on port ${port}`)).toBeVisible();
  await expect(settings.getByText("1 of 1 display is connected.")).toBeVisible();
  expect(await settings.evaluate(() => localStorage.getItem("studio.kept"))).toBe("yes");
  await display.waitForURL((url) => Number(url.port) === port);
  await expect(stage).toContainText(/142\s*°F/);
  // Somebody else can have the port before now.
  await expect(async () => {
    const next = createServer();
    await new Promise((done, failed) => next.once("error", failed).listen(before, "127.0.0.1", done));
    await new Promise((done) => next.close(done));
  }).toPass();
});

test("what can't be saved stops a backup and a restore, until the user goes on without it", async ({ page }) => {
  await pc.server.kill();
  await pc.start();
  const token = JSON.parse(readFileSync(join(pc.server.folder, "state/run.json"), "utf8")).token;
  const count = async () => (await (await pc.ask("GET", "api/backups")).json()).backups.length;
  await pc.ask("POST", "api/backups");
  const before = await count();
  await page.goto(pc.server.studio("units").replace("/studio/", "/studio/?window=settings"));
  await giveToken(page, token);
  // Another test can have chosen the other one.
  const now = await page.getByRole("radio", { name: /^°[CF]$/, checked: true }).textContent();
  const first = page.getByRole("radio", { name: now });
  const no = { status: 422, json: { error: { code: "invalid", say: "Not this one." } } };
  await page.route("**/api/files/settings", (route) =>
    route.request().method() === "PUT" ? route.fulfill(no) : route.continue(),
  );
  await page.getByRole("radio", { name: /^°[CF]$/, checked: false }).click();
  // By the list, which asks nothing: another address asks first once the server has said no.
  await page.getByRole("navigation", { name: "Settings categories" }).getByText("Backups", { exact: true }).click();

  await page.getByRole("button", { name: "Back up now" }).click();
  const without = page.getByRole("button", { name: "Back up without them" });
  await expect(without).toBeVisible();
  expect(await count()).toBe(before);
  await without.click();
  await expect.poll(count).toBe(before + 1);

  await page
    .getByRole("button", { name: /^Restore backup from/ })
    .last()
    .click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "Restore", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Nothing was restored");
  expect(await count()).toBe(before + 1);
  await dialog.getByRole("button", { name: "Restore without them" }).click();
  await expect(dialog).toBeHidden();
  await page.evaluate(() => location.assign("#units"));
  await expect(first).toBeChecked();
});
