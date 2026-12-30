import { expect, test } from "@playwright/test";
import { madeUpPc } from "./made-up.mjs";
import { giveToken } from "./server.mjs";

let pc;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  pc = await madeUpPc((now) => ({ "libre._intelcpu_0_load_0": { name: "CPU Total", value: now.load, unit: "%" } }));
  pc.now.load = 12;
});

test.afterAll(() => pc?.remove());

test("the values fill, and go on after the server was started again", async ({ page }) => {
  const first = await pc.start();
  await page.goto(pc.server.studio("sources/values"));
  await giveToken(page, first);
  // There can be hundreds, and only those in view are followed.
  await page.getByRole("searchbox", { name: "Search values" }).fill("CPU Total");
  const row = page.getByRole("row", { name: "CPU Total" });
  await expect(row).toContainText("12 %");
  pc.now.load = 34;
  await expect(row).toContainText("34 %");

  await pc.server.kill();
  await expect(row).toContainText("s ago");
  pc.now.load = 56;
  await giveToken(page, await pc.start());
  await expect(row).toContainText("56 %", { timeout: 15_000 });
  await expect(row).toContainText("now");
});
