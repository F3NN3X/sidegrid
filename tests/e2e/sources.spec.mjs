import { existsSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { listen } from "./listen.mjs";
import { giveToken, ownServer, savedDoc } from "./server.mjs";

// A made-up sensor program. The ports where Sidegrid would look for the real ones are this one's alone.
let load = 12;
const program = createServer(({ url }, answer) => {
  const sensors = { "libre._intelcpu_0_load_0": { name: "CPU Total", value: load, unit: "%" } };
  answer.setHeader("content-type", "application/json");
  answer.end(JSON.stringify(url === "/api" ? { app: "rust-panel", version: "1.2" } : { sensors }));
});
const KEY = "ipi_made-up";
const own = { key: "libre:/amdcpu/0/load/0", unit: "%", status: "live" };
const says = {
  "/healthz": "ok",
  "/api/session": { engineVersion: "2.0.0", protocol: 2 },
  "/api/sensors": [{ ...own, source: "libre", group: "Made up", name: "CPU Total", type: "number" }],
  "/api/sensors/values": [{ ...own, now: 56 }],
};
/** In the place of InfoPanel 2. */
const infopanel = createServer(({ url, headers }, answer) => {
  const isIn = url === "/healthz" || headers.authorization === `Bearer ${KEY}`;
  if (!isIn || !says[url]) answer.statusCode = isIn ? 404 : 401;
  answer.end(url === "/healthz" ? says[url] : JSON.stringify(isIn ? says[url] : undefined));
});
let port;
let server;
/** Which program is chosen, as it is on the disk. */
const chosen = () => {
  const file = join(server.folder, "state/settings.json");
  return existsSync(file) ? savedDoc(file).network?.data.address : undefined;
};

test.beforeAll(async () => {
  test.setTimeout(600_000);
  await listen(program);
  port = program.address().port;
  // It isn't started yet.
  await new Promise((done) => program.close(done));
  await listen(infopanel);
  const ports = { SIDEGRID_SENSOR_PORTS: String(port), SIDEGRID_INFOPANEL_PORTS: String(infopanel.address().port) };
  server = ownServer("clock,sensor-api,sensors-rust-panel,sensors-infopanel", ports);
});

test.afterAll(async () => {
  await server?.remove();
  for (const one of [program, infopanel]) {
    one.closeAllConnections();
    one.close();
  }
});

// Good test, it found this: a message named an address where it should have said this PC.
test("from an empty folder to a value that lives, with a name of its own", async ({ page }) => {
  test.setTimeout(150_000);
  const token = await server.start();
  await page.goto(server.studio("sources"));
  await giveToken(page, token);
  const sensors = page.getByRole("region", { name: "Local PC sensors" });
  await expect(sensors).toContainText("No sensor app detected");
  await expect(sensors).toContainText("Start Rust Panel");
  // Nobody chose: it is found by itself, and InfoPanel 2 is only chosen once it is connected.
  const from = (name) => sensors.getByRole("radio", { name });
  await expect(from("Auto-detect")).toBeChecked();
  // The arrows only move the focus.
  await from("Auto-detect").focus();
  await page.keyboard.press("ArrowDown");
  await expect(from("Rust Panel")).toBeFocused();
  await expect(from("Auto-detect")).toBeChecked();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  const connection = page.getByRole("form", { name: "InfoPanel 2" });
  await connection.getByLabel("Link or token").fill("http://pc.example:7628/auth/made-up");
  await connection.getByRole("button", { name: "Save" }).click();
  await expect(connection.getByRole("alert")).toContainText("won't send the key to another PC");
  await connection.getByLabel("Link or token").fill("");
  await connection.getByRole("button", { name: "Close" }).click();
  await expect(from("Auto-detect")).toBeChecked();
  expect(chosen()).toBeUndefined();

  await sensors.getByRole("button", { name: "Change Rust Panel address" }).click();
  const form = page.getByRole("form", { name: "Rust Panel" });
  await form.getByRole("button", { name: "Test" }).click();
  await expect(form.getByRole("alert")).toContainText("No response on this PC");
  await form.getByRole("radio", { name: "Another PC" }).click();
  await form.getByLabel("Address").fill(`127.0.0.1:${port}`);
  await form.getByRole("button", { name: "Test" }).click();
  await expect(form.getByRole("alert")).toContainText("No response at");
  // The program is started, as the page said, and is found by itself.
  await new Promise((done) => program.listen(port, "127.0.0.1", done));
  await form.getByRole("button", { name: "Test" }).click();
  await expect(form.getByRole("status")).toContainText("Rust Panel 1.2 connected · 1 reading");
  await form.getByRole("radio", { name: "This PC" }).click();
  await form.getByRole("button", { name: "Close" }).click();
  await expect(sensors).toContainText("Rust Panel 1.2 gives 1 reading.", { timeout: 40_000 });
  await expect(from("Auto-detect")).toBeChecked();

  // The address that goes is named.
  await sensors.getByRole("button", { name: "Change Rust Panel address" }).click();
  await form.getByRole("radio", { name: "Another PC" }).click();
  await form.getByLabel("Address").fill(`127.0.0.1:${port}`);
  await form.getByRole("button", { name: "Save" }).click();
  await expect.poll(chosen).toBe(`http://127.0.0.1:${port}`);
  // The cards move once there is no form beside them.
  await expect(form).toBeHidden();
  // Its address is kept beside the choice, and is no card of its own.
  await expect(page.getByRole("listitem", { name: "Clock" })).toBeVisible();
  await expect(page.getByRole("listitem", { name: "Rust Panel" })).toHaveCount(0);
  await from("Auto-detect").click();
  await expect(page.getByRole("status", { name: "Messages" })).toContainText(`before was 127.0.0.1:${port}.`);
  expect(chosen()).toBeUndefined();

  // Its button only connects. With its radio it is chosen once that is saved, and what is typed stays. It still is when the page is loaded again.
  await sensors.getByRole("button", { name: "Connect InfoPanel 2" }).click();
  await expect(connection).not.toContainText("Once this is saved");
  await connection.getByLabel("Link or token").fill(KEY);
  await from("InfoPanel 2").click();
  await expect(connection).toContainText("Once this is saved");
  await connection.getByRole("button", { name: "Save" }).click();
  await expect(from("InfoPanel 2")).toBeChecked();
  await expect.poll(chosen).toBe("http://infopanel-2.localhost");
  await page.reload();
  await giveToken(page, token);
  await expect(from("InfoPanel 2")).toBeChecked();
  await expect(sensors).toContainText("InfoPanel 2.0.0 gives 1 reading.", { timeout: 40_000 });
  await expect(sensors).toContainText("Running. You can choose its values for a card.");
  // Its values can be chosen beside those of the main one. Both have a value of this name, and each its own number.
  const card = { id: "clock", widget: "sidegrid/clock", at: [0, 0, 4, 2] };
  const pages = [
    { id: "main", title: "Main", cards: [card] },
    { id: "other", title: "Other", cards: [{ ...card, id: "second" }] },
  ];
  const size = { size: { width: 800, height: 480 }, grid: { columns: 4, rows: 2 } };
  const made = await page.request.put(new URL("/api/files/screens/desk", server.display()).href, {
    data: { format: 1, title: "Desk", ...size, theme: "sidegrid/classic", pages },
    headers: { Authorization: `Bearer ${token}`, "If-None-Match": "*" },
  });
  expect(made.status(), await made.text()).toBe(201);
  const rules = await page.context().newPage();
  await rules.goto(server.studio("rules"));
  await giveToken(rules, token);
  await rules.getByRole("button", { name: "New rule" }).click();
  await rules.getByRole("button", { name: "Choose a value" }).click();
  await rules.getByRole("combobox", { name: "Search values" }).fill("rust panel cpu total");
  await expect(rules.getByRole("option", { name: "CPU Total" })).toContainText("12 %", { timeout: 40_000 });
  await rules.getByRole("combobox", { name: "Search values" }).fill("sensors.libre cpu total");
  await expect(rules.getByRole("option", { name: "CPU Total" })).toContainText("56 %");
  await rules.close();
  // It ends: the other one is offered, and taken only when the user says so.
  infopanel.closeAllConnections();
  await new Promise((done) => infopanel.close(done));
  await sensors.getByRole("button", { name: "Use Rust Panel" }).click({ timeout: 40_000 });
  await expect(from("Rust Panel")).toBeChecked();
  await expect(sensors).toContainText(`Rust Panel 1.2 gives 1 reading, from 127.0.0.1:${port}.`, { timeout: 40_000 });
  // Its address from before, which was kept beside the choice.
  expect(chosen()).toBe(`http://127.0.0.1:${port}`);

  await page.getByRole("button", { name: "All values" }).click();
  const search = page.getByRole("searchbox", { name: "Search values" });
  await search.fill("sensors.libre total cpu");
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
  await search.fill("sensors.libre total cpu");

  await row.getByRole("button").click();
  const details = page.getByRole("complementary", { name: "Details" });
  await expect(details).toContainText("Not in use.");
  await details.getByLabel("Display name").fill("How busy it is");
  await search.fill("busy");
  const named = page.getByRole("row", { name: "How busy it is" });
  await expect(named).toContainText("34 %");
  await details.getByRole("button", { name: "Reset Display name" }).click();
  await expect(named).toBeHidden();
  await search.fill("sensors.libre total cpu");
  await expect(row).toContainText("34 %");
});
