import { writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

// Of the sources only the clock and the sensors, and those from a stand-in here.
let load = 12;
let api;
let server;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  server = ownServer("clock,sensor-api");
  api = createServer((_, answer) => {
    const sensors = { "libre._intelcpu_0_load_0": { name: "CPU Total", value: load, unit: "%" } };
    answer.setHeader("content-type", "application/json");
    answer.end(JSON.stringify({ sensors }));
  });
  await new Promise((done) => api.listen(0, "127.0.0.1", done));
  const address = `http://127.0.0.1:${api.address().port}`;
  writeFileSync(
    join(server.folder, "state/settings.json"),
    JSON.stringify({ format: 1, network: { data: { address } } }),
  );
});

test.afterAll(async () => {
  await server?.remove();
  api?.close();
});

test("the values fill, and go on after the server was started again", async ({ page }) => {
  const first = await server.start();
  await page.goto(server.studio("sources/values"));
  await giveToken(page, first);
  // There can be hundreds, and only those in view are followed.
  await page.getByRole("searchbox", { name: "Search the values" }).fill("CPU Total");
  const row = page.getByRole("row", { name: "CPU Total" });
  await expect(row).toContainText("12 %");
  load = 34;
  await expect(row).toContainText("34 %");

  await server.kill();
  await expect(row).toContainText("s ago");
  load = 56;
  await giveToken(page, await server.start());
  await expect(row).toContainText("56 %", { timeout: 15_000 });
  await expect(row).toContainText("now");
});

test("groups are folded and found again, and a number has a line", async ({ page }) => {
  // The other test can have ended it.
  await server.kill();
  const token = await server.start();
  await page.goto(server.studio("sources/values"));
  await giveToken(page, token);
  const first = page.getByRole("button", { name: /^This PC \d+$/, expanded: true });
  const sensors = page.getByRole("button", { name: /^Sensors/, expanded: false });
  const row = page.getByRole("row", { name: "CPU Total" });
  await expect(first).toBeVisible();
  await page.getByRole("button", { name: "Collapse all" }).click();
  await expect(first).toBeHidden();
  await expect(sensors).toBeVisible();
  // It is still so after the user was somewhere else.
  await page.getByRole("button", { name: "Coding agents", exact: true }).first().click();
  await page.getByRole("button", { name: "All values" }).click();
  await expect(sensors).toBeVisible();
  // A search looks in all of them, and changes none.
  const search = page.getByRole("searchbox", { name: "Search the values" });
  await search.fill("cpu total");
  await expect(row).toBeVisible();
  load = 71;
  await expect(row.locator("path")).toHaveAttribute("d", /H/);
  await search.fill("");
  await expect(sensors).toBeVisible();
  await expect(row).toBeHidden();
  // One source has a place of its own.
  await page
    .getByRole("group", { name: "Values of" })
    .getByRole("button", { name: /^Sensors/ })
    .click();
  await expect(row).toBeVisible();
  await expect(page).toHaveURL(/#sources\/values\/sensors$/);
  await page.getByRole("button", { name: "Name or hide it" }).click();
  await expect(page.getByRole("complementary", { name: "Details" })).toContainText("Offer its values");
});

test("the list stays where it is when the group of a chosen value is folded and unfolded", async ({ page }) => {
  await server.kill();
  const token = await server.start();
  await page.goto(server.studio("sources/values"));
  await giveToken(page, token);
  const list = page.getByRole("table", { name: "Values" }).locator("tbody");
  const header = page.getByRole("table", { name: "Values" }).getByRole("button", { name: /^This PC \d+$/ });
  const chosen = page.locator('[aria-current="true"] [data-tip]');
  await expect(header).toBeVisible();
  await list.evaluate((node) => node.scrollTo(0, 34 * 45));
  await page.locator('[aria-rowindex="50"] button').click();
  const id = await chosen.getAttribute("data-tip");
  await list.evaluate((node) => node.scrollTo(0, 0));
  for (const isOpen of ["false", "true"]) {
    await header.press("Enter");
    await expect(header).toHaveAttribute("aria-expanded", isOpen);
    await expect(header).toBeFocused();
  }
  // Nor when a search that hid it ends.
  const search = page.getByRole("searchbox", { name: "Search the values" });
  await search.fill("nothing has this name");
  await expect(list).toBeHidden();
  await search.fill("");
  await expect(header).toBeVisible();
  expect(await list.evaluate((node) => node.scrollTop)).toBe(0);
  // One that is chosen from somewhere else is still looked for.
  await page.evaluate((to) => {
    location.hash = `sources/values/open/${to}`;
  }, "now");
  await expect(chosen).toHaveAttribute("data-tip", "now");
  await expect(chosen).toBeInViewport();
  expect(id).not.toBe("now");
});
