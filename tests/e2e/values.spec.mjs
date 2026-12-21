import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "@playwright/test";

// The server itself, on a folder of its own. Of the sources only the clock and the sensors, and those from a stand-in here: nothing
// is read of the PC that runs this.
let load = 12;
let api;
let server;
let folder;
let port = 0;

/** Starts it, and gives its token. */
async function start() {
  const started = spawn("target/debug/sidegrid-server", {
    env: {
      ...process.env,
      SIDEGRID_DATA_DIR: folder,
      SIDEGRID_PORT: String(port),
      SIDEGRID_SOURCES: "clock,sensor-api",
    },
    stdio: ["ignore", "pipe", "ignore"],
  });
  server = started;
  const ready = await new Promise((done, failed) => {
    started.stdout.once("data", (line) => done(String(line)));
    started.once("exit", (code) => failed(new Error(`the server ended with ${code}`)));
  });
  port = JSON.parse(ready).port;
  return JSON.parse(readFileSync(join(folder, "state/run.json"), "utf8")).token;
}

async function kill() {
  if (!server || server.exitCode !== null) return;
  const ended = new Promise((done) => server?.once("exit", done));
  server.kill();
  await ended;
}

/** As the app does each time the page is loaded or the server is another one. */
const giveToken = (page, token) =>
  page.evaluate((detail) => window.dispatchEvent(new CustomEvent("sidegrid-token", { detail })), token);

test.beforeAll(async () => {
  test.setTimeout(600_000);
  execFileSync("cargo", ["build", "--quiet", "--locked", "-p", "sidegrid-server"], { stdio: "inherit" });
  api = createServer((_, answer) => {
    const sensors = { "libre._intelcpu_0_load_0": { name: "CPU Total", value: load, unit: "%" } };
    answer.setHeader("content-type", "application/json");
    answer.end(JSON.stringify({ sensors }));
  });
  await new Promise((done) => api.listen(0, "127.0.0.1", done));
  folder = mkdtempSync(join(tmpdir(), "sidegrid-e2e-"));
  mkdirSync(join(folder, "state"));
  const address = `http://127.0.0.1:${api.address().port}`;
  writeFileSync(join(folder, "state/settings.json"), JSON.stringify({ format: 1, network: { data: { address } } }));
});

test.afterAll(async () => {
  await kill();
  api?.close();
  if (folder) rmSync(folder, { recursive: true, force: true, maxRetries: 5 });
});

test("the values fill, and go on after the server was started again", async ({ page }) => {
  const first = await start();
  await page.goto(`http://127.0.0.1:${port}/studio/`);
  await giveToken(page, first);
  const row = page.getByRole("row", { name: "CPU Total" });
  await expect(row).toContainText("12 %");
  load = 34;
  await expect(row).toContainText("34 %");

  await kill();
  await expect(row).toContainText("s ago");
  load = 56;
  await giveToken(page, await start());
  await expect(row).toContainText("56 %", { timeout: 15_000 });
  await expect(row).toContainText("now");
});
