// One monitor with a window of Sidegrid and a panel of Rust Panel. Pages stand in for both, and a file for Rust Panel's settings: the real
// ones are never read.
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let folder;
let server;

test.beforeAll(() => {
  test.setTimeout(600_000);
  folder = mkdtempSync(join(tmpdir(), "sidegrid-shown-twice-"));
  server = ownServer("clock", { SIDEGRID_RUST_PANEL_FILE: join(folder, "config.toml") });
});

test.afterAll(async () => {
  await server?.remove();
  rmSync(folder, { recursive: true, force: true });
});

const PATH = String.raw`\\?\DISPLAY#ABC1234#made-up`;

test("a monitor with a window and a page in Rust Panel is said, until one goes or it is meant so", async ({
  page: studio,
  context,
}) => {
  const token = await server.start();
  const { origin } = new URL(server.display());
  const headers = { Authorization: `Bearer ${token}` };
  const { request } = studio;
  const displays = async () => (await (await request.get(`${origin}/api/files/displays`, { headers })).json()).displays;
  const put = await request.put(`${origin}/api/files/displays`, {
    headers: { ...headers, "If-None-Match": "*" },
    data: {
      format: 1,
      displays: [
        { id: "bar", title: "Bar", kind: "window", monitor: "Example bar", path: PATH, brightness: 70 },
        { id: "side", title: "Side", kind: "page" },
      ],
    },
  });
  expect(put.ok(), await put.text()).toBe(true);
  const keyOf = async (path) => (await (await request.post(`${origin}/api/displays/${path}`, { headers })).json()).key;
  const [bar, side] = [await keyOf("bar/window"), await keyOf("side/address")];
  const address = `${server.display()}#${side}`;
  const rustPanel = (enabled) => {
    const lines = [`url = "${address}"`, `enabled = ${enabled}`, "[panels.monitor]", `id = '${PATH.toLowerCase()}'`];
    const text = ["version = 1", "[[panels]]", ...lines, ""].join("\n");
    writeFileSync(join(folder, "config.toml"), text);
    return text;
  };
  rustPanel(false);
  const window = await context.newPage();
  await window.goto(`${server.display()}#${bar}`);
  await (await context.newPage()).goto(address);

  await studio.goto(server.studio("screens"));
  await giveToken(studio, token);
  /** What the server says the next time the studio asks. */
  const looked = async () => (await studio.waitForResponse("**/api/shown-twice")).text();
  const cards = studio.getByText("Two displays on one monitor");
  const areOn = async () => {
    for (const name of ["Bar", "Side"])
      await expect(studio.getByRole("article", { name }).getByText("Connected", { exact: true })).toBeVisible();
  };
  await areOn();
  expect(JSON.parse(await looked())).toEqual({ twice: [] });

  const text = rustPanel(true);
  const note = studio.getByText("“Example bar” shows Sidegrid twice");
  await expect(note).toContainText("“Bar” in a window of its own, and “Side” in Rust Panel");
  await expect(cards).toHaveCount(2);
  expect(JSON.parse(await looked())).toEqual({ twice: [{ window: "bar", page: "side" }] });

  await studio.getByRole("button", { name: "Keep both" }).click();
  await expect(note).toHaveCount(0);
  await studio.reload();
  const again = looked();
  await giveToken(studio, token);
  expect(JSON.parse(await again).twice).toHaveLength(1);
  await areOn();
  await expect(note).toHaveCount(0);
  await expect(cards).toHaveCount(0);

  await studio.evaluate(() => localStorage.removeItem("studio.monitors.twice"));
  await studio.reload();
  await giveToken(studio, token);
  await studio.getByRole("button", { name: "Close the window of “Bar”" }).click();
  expect((await displays())[0].kind).toBe("window");
  await studio.getByRole("button", { name: "Close the window", exact: true }).click();
  await expect(note).toHaveCount(0);
  // Its settings stay, its page is over, and nothing was written for Rust Panel.
  const [own] = await displays();
  expect(own).toMatchObject({ id: "bar", kind: "page", brightness: 70 });
  expect(own.path).toBeUndefined();
  await expect(window.getByRole("heading", { name: /^[A-Z]{6}$/ })).toBeVisible();
  expect(readFileSync(join(folder, "config.toml"), "utf8")).toBe(text);
  const logs = join(server.folder, "logs");
  for (const log of readdirSync(logs)) expect(readFileSync(join(logs, log), "utf8")).not.toContain(side);
});
