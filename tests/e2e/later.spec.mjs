import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let server;
const later = {
  "state/displays.json": { format: 1, savedBy: "9999.1.0", displays: [], new: true },
  "mine/screens/desk/screen.json": { format: 2, savedBy: "9999.1.0", title: "Desk" },
};

test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock");
});

const pathOf = (file) => join(server.folder, file);

test.afterAll(() => server?.remove());

test("the studio says which files a later version saved, and leaves them", async ({ page }) => {
  for (const [file, doc] of Object.entries(later)) {
    mkdirSync(dirname(pathOf(file)), { recursive: true });
    writeFileSync(pathOf(file), JSON.stringify(doc));
  }
  const token = await server.start();
  await page.goto(server.studio("screens"));
  await giveToken(page, token);
  const said = page.getByRole("dialog", { name: "A newer version of Sidegrid saved these files" });
  await expect(said.getByRole("listitem")).toHaveText([
    "state/displays.json, saved by Sidegrid 9999.1",
    "mine/screens/desk/screen.json, saved by Sidegrid 9999.1",
  ]);
  await expect(said).toContainText("put back a backup from before the update");
  await said.locator("footer").getByRole("button", { name: "Close" }).click();
  await expect(said).toBeHidden();
  for (const [file, doc] of Object.entries(later)) expect(readFileSync(pathOf(file), "utf8")).toBe(JSON.stringify(doc));
});
