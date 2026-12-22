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
