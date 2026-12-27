import { createServer } from "node:http";
import { expect, test } from "@playwright/test";
import { giveToken, listen, ownServer } from "./server.mjs";

// A made-up sensor program. The ports where Sidegrid would look for the real ones are this one's alone.
let load = 12;
const program = createServer(({ url }, answer) => {
  const sensors = { "libre._intelcpu_0_load_0": { name: "CPU Total", value: load, unit: "%" } };
  answer.setHeader("content-type", "application/json");
  answer.end(JSON.stringify(url === "/api" ? { app: "rust-panel", version: "1.2" } : { sensors }));
});
let port;
let server;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  await listen(program);
  port = program.address().port;
  // It isn't started yet.
  await new Promise((done) => program.close(done));
  server = ownServer("clock,sensor-api", { SIDEGRID_SENSOR_PORTS: String(port) });
});

test.afterAll(async () => {
  await server?.remove();
  program.closeAllConnections();
  program.close();
});

test("from an empty folder to a value that lives, with a name of its own", async ({ page }) => {
  test.setTimeout(60_000);
  const token = await server.start();
  await page.goto(server.studio("sources"));
  await giveToken(page, token);
  const sensors = page.getByRole("region", { name: "Sensors of this PC" });
  await expect(sensors).toContainText("No sensors yet");
  await expect(sensors).toContainText("Start Rust Panel");
  await sensors.getByRole("button", { name: "Connect InfoPanel 2" }).click();
  const infopanel = page.getByRole("form", { name: "InfoPanel 2" });
  await infopanel.getByLabel("Link or token").fill("http://pc.example:7628/auth/made-up");
  await infopanel.getByRole("button", { name: "Save" }).click();
  await expect(infopanel.getByRole("alert")).toContainText("another place than this PC");
  await infopanel.getByLabel("Link or token").fill("");
  await infopanel.getByRole("button", { name: "Close" }).click();
  await page.getByRole("button", { name: "Overview" }).click();

  await sensors.getByRole("button", { name: "Change where the sensors come from" }).click();
  const form = page.getByRole("form", { name: "Sensors of this PC" });
  await form.getByLabel("Address").fill("InfoPanel 2");
  await form.getByRole("button", { name: "Try" }).click();
  await expect(form.getByRole("alert")).toContainText("InfoPanel 2 isn't connected");
  await form.getByLabel("Address").fill(`127.0.0.1:${port}`);
  await form.getByRole("button", { name: "Try" }).click();
  await expect(form.getByRole("alert")).toContainText("Nothing answers");
  // The program is started, as the page said, and is found by itself.
  await new Promise((done) => program.listen(port, "127.0.0.1", done));
  await form.getByRole("button", { name: "Try" }).click();
  await expect(form.getByRole("status")).toContainText("Rust Panel 1.2 answers, with 1 reading");
  await form.getByLabel("Address").fill("");
  await form.getByRole("button", { name: "Close" }).click();
  await expect(sensors.getByRole("row", { name: "Rust Panel 1.2" })).toContainText("The main one", { timeout: 40_000 });

  await page.getByRole("button", { name: "All values" }).click();
  const search = page.getByRole("searchbox", { name: "Search the values" });
  await search.fill("total cpu");
  const row = page.getByRole("row", { name: "CPU Total" });
  await expect(row).toContainText("12 %");
  load = 34;
  await expect(row).toContainText("34 %");

  // A tip that is part of what the window is moved by froze the app while a list was scrolled.
  await row.getByRole("button").hover();
  const tip = page.locator('[popover="manual"]:popover-open');
  await expect(tip).toBeVisible();
  expect(await tip.evaluate((node) => getComputedStyle(node).getPropertyValue("app-region"))).toBe("none");

  // The list goes when nothing is found, and the next one is as long as it was: the last value is there too.
  await search.fill("nothing has this name");
  await page.getByRole("button", { name: "Show all" }).click();
  const list = page.getByRole("table", { name: "Values" });
  await list.locator("tbody").evaluate((node) => node.scrollTo(0, node.scrollHeight));
  await expect(list.locator(`[aria-rowindex="${await list.getAttribute("aria-rowcount")}"]`)).toBeInViewport();
  await search.fill("total cpu");

  await row.getByRole("button").click();
  const details = page.getByRole("complementary", { name: "Details" });
  await expect(details).toContainText("Nothing of yours uses it.");
  await details.getByLabel("Your name for it").fill("How busy it is");
  await search.fill("busy");
  const named = page.getByRole("row", { name: "How busy it is" });
  await expect(named).toContainText("34 %");
  await details.getByRole("button", { name: "Put Your name for it back" }).click();
  await expect(named).toBeHidden();
  await search.fill("total cpu");
  await expect(row).toContainText("34 %");
});
