// Setting up a touchscreen, in the studio and on the display's own page. Recordings stand in for it, in the format of touch-kit and with the
// descriptor of a real one: none is ever looked for on the PC, and the app that would give one back to Windows is only a made-up answer.
import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let folder;
let plugged;
let server;
let token;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  folder = mkdtempSync(join(tmpdir(), "sidegrid-touch-setup-"));
  plugged = join(folder, "in");
  mkdirSync(plugged);
  server = ownServer("clock", { SIDEGRID_TOUCH: plugged });
  token = await server.start();
});

test.afterAll(async () => {
  await server?.remove();
  rmSync(folder, { recursive: true, force: true });
});

const pullOut = (port = "one") => rmSync(join(plugged, `${port}.jsonl`), { force: true });
function plugIn(port = "one") {
  renameSync(join(folder, "next"), join(plugged, `${port}.jsonl`));
}

/** One report: each finger is 6 bits of its number after a bit that says it is down, then where it is, then how many there are. */
function report(fingers) {
  const bytes = Buffer.alloc(64);
  bytes[0] = 4;
  fingers.forEach(([x, y], i) => {
    const at = 1 + i * 5;
    bytes[at] = 0x40 | i;
    bytes.writeUInt16LE(Math.round(x * 0x4000), at + 1);
    bytes.writeUInt16LE(Math.round(y * 0x4000), at + 3);
  });
  bytes[55] = fingers.length;
  return bytes.toString("hex");
}

/** A touchscreen that is touched here once, as soon as the display has shown what to touch, and then no more. */
function touchedAt(...fingers) {
  const [head] = readFileSync("crates/sidegrid-touch/recordings/tap.jsonl", "utf8").split("\n");
  const frames = [...Array(8).fill(fingers), []];
  const lines = frames.map((all, i) => JSON.stringify({ t_ms: 1200 + i * 12, report: report(all) }));
  writeFileSync(join(folder, "next"), `${[head, ...lines].join("\n")}\n`);
}

const display = { id: "bar", title: "Bar", kind: "page", dots: true };

test("a touchscreen is set up from the first touch to the last, and what goes wrong on the way counts for nothing", async ({
  page: glass,
  context,
}) => {
  // Each touch has a touchscreen plugged in anew.
  test.setTimeout(240_000);
  const { origin } = new URL(server.display());
  const headers = { Authorization: `Bearer ${token}` };
  const path = `${origin}/api/files/displays`;
  const etag = (await glass.request.get(path, { headers })).headers().etag;
  const made = await glass.request.put(path, {
    headers: { ...headers, ...(etag ? { "If-Match": etag } : { "If-None-Match": "*" }) },
    data: { format: 1, displays: [display] },
  });
  expect(made.ok(), await made.text()).toBe(true);
  const panel = async () => (await (await glass.request.get(path, { headers })).json()).displays[0].panel;
  const given = await glass.request.post(`${origin}/api/displays/bar/address`, { headers });
  const own = `${server.display()}#${(await given.json()).key}`;
  await glass.setViewportSize({ width: 1920, height: 550 });
  await glass.goto(own);

  const studio = await context.newPage();
  // As the app does it. What Windows is asked is only an answer here.
  await studio.addInitScript(() => {
    window.asked = [];
    window.answer = "no";
    window.__TAURI_INTERNALS__ = {
      invoke: async (command, given) => {
        if (command !== "give_back_touchscreen") return undefined;
        window.asked.push(given);
        return window.answer;
      },
    };
  });
  await studio.goto(server.studio("screens/display/bar"));
  await giveToken(studio, token);
  const setUp = studio.getByRole("button", { name: "Set up touch" });
  const goOn = studio.getByRole("button", { name: "Go on with the set-up" });
  const dialog = studio.getByRole("dialog");
  const targets = glass.locator(".targets");
  /** Both say it. */
  const says = async (text) => {
    await expect(targets).toContainText(text);
    await expect(dialog).toContainText(text);
  };
  const close = async () => {
    await dialog.getByRole("button", { name: "Close", exact: true }).last().click();
    await expect(targets).toHaveCount(0);
  };

  // The mouse is no finger, and one that Windows knows of is all there is to it.
  await setUp.click();
  await says("Touch the circle");
  await glass.mouse.click(960, 330);
  await close();
  expect(await panel()).toBeUndefined();

  // Nothing is plugged in, and then there is one that can be read.
  await setUp.click();
  await dialog.getByRole("button", { name: "Nothing happens" }).click();
  await expect(dialog).toContainText("Windows knows of no touchscreen on USB that is free");
  // It lies there turned by half, so a finger at the left is told as one at the right.
  touchedAt([0.85, 0.8], [0.5, 0.5]);
  plugIn();
  await says("1 of 2. More than one finger was on it");
  /** One touch after the other: it is unplugged in between, which both say too. */
  const touch = async (x, y) => {
    pullOut();
    await says("Touchscreen not found");
    touchedAt([x, y]);
    plugIn();
  };
  await touch(0.84, 0.81);
  await says("2 of 2");

  // The display's page is closed in the middle, and is there again.
  await glass.goto("about:blank");
  await expect(dialog).toContainText("isn't open now");
  await glass.goto(own);
  await says("2 of 2");
  await expect(dialog).not.toContainText("isn't open now");
  await touch(0.14, 0.79);
  await says("1 of 4");
  await expect.poll(panel).toEqual({ port: "one", turn: 180 });

  // Another window of the studio does it only when it is told to, and then the first one stops.
  const other = await (await studio.context().browser().newContext()).newPage();
  await other.goto(server.studio("screens/display/bar"));
  await giveToken(other, token);
  await other.getByRole("button", { name: "Go on with the set-up" }).click();
  await expect(other.getByRole("dialog")).toContainText("in another window of the studio");
  await says("1 of 4");
  await other.getByRole("button", { name: "Go on here" }).click();
  await expect(other.getByRole("dialog")).toContainText("1 of 4");
  await expect(dialog).toContainText("in another window of the studio");
  await other.context().close();
  await dialog.getByRole("button", { name: "Go on here" }).click();
  await says("1 of 4");

  // The studio's part is closed too, and it goes on there.
  await close();
  await goOn.click();
  await says("1 of 4");
  await touch(0.92, 0.88);
  await says("2 of 4");
  await touch(0.92, 0.88);
  await says("2 of 4. That is where you touched before");
  await touch(0.12, 0.88);
  await says("3 of 4");
  await touch(0.12, 0.08);
  await says("4 of 4");
  await touch(0.92, 0.08);
  await says("Press the button");
  // Now the glass and the display are one: the middle of the button is found by what was worked out.
  const at = (circle, from, to) => from + ((to - from) * (circle - 0.1)) / 0.8;
  await touch(at(0.8, 0.92, 0.12), at(0.8, 0.88, 0.08));
  await says("It came down beside the button");
  // Closed at the last step, it goes on at that one.
  await close();
  await studio.getByRole("button", { name: "Set it right again" }).click();
  await says("Press the button");
  await touch(at(0.35, 0.92, 0.12), at(0.62, 0.88, 0.08));
  await says("Touch works");
  await dialog.getByRole("button", { name: "Done" }).click();
  await expect(targets).toHaveCount(0);
  await expect.poll(async () => (await panel()).points.map((point) => point.at)).toHaveLength(4);
  await expect(studio.getByText("Touchscreen connected")).toBeVisible();

  // Back to Windows: with a no all stays as it is, and with a yes the display has it no more.
  const back = studio.getByRole("button", { name: "Give it back to Windows" });
  await back.click();
  await dialog.getByRole("button", { name: "Give it back" }).click();
  await expect(dialog).toContainText("You answered No");
  expect((await panel()).turn).toBe(180);
  await studio.evaluate(() => {
    window.answer = "done";
  });
  await dialog.getByRole("button", { name: "Ask again" }).click();
  await expect(dialog).toContainText("again.");
  await dialog.getByRole("button", { name: "Done" }).click();
  await expect.poll(panel).toBeUndefined();
  expect(await studio.evaluate(() => window.asked)).toEqual([{ usb: "0000:0000" }, { usb: "0000:0000" }]);
});

test("of two touchscreens the one that is touched is taken, and a touch that Windows knows of is all there is to do", async ({
  browser,
}) => {
  const headers = { Authorization: `Bearer ${token}` };
  const context = await browser.newContext({ hasTouch: true, viewport: { width: 550, height: 960 } });
  const glass = await context.newPage();
  const { origin } = new URL(server.display());
  const given = await glass.request.post(`${origin}/api/displays/bar/address`, { headers });
  await glass.goto(`${server.display()}#${(await given.json()).key}`);
  const studio = await context.newPage();
  await studio.setViewportSize({ width: 1280, height: 800 });
  await studio.goto(server.studio("screens/display/bar"));
  await giveToken(studio, token);
  const dialog = studio.getByRole("dialog");
  pullOut();
  // The first one is never touched.
  const [silent] = readFileSync("crates/sidegrid-touch/recordings/tap.jsonl", "utf8").split("\n");
  writeFileSync(join(folder, "next"), `${silent}\n`);
  plugIn("a");
  touchedAt([0.15, 0.2]);
  plugIn("b");
  await studio.getByRole("button", { name: "Set up touch" }).click();
  await expect(dialog).toContainText("now number 1");
  await expect(dialog).toContainText("2 of 2");
  await dialog.getByRole("button", { name: "Close", exact: true }).last().click();
  await expect(glass.locator(".targets")).toHaveCount(0);
  pullOut("a");
  pullOut("b");
  await expect(async () => {
    const answer = await glass.request.get(`${origin}/api/touchscreens`, { headers });
    expect((await answer.json()).touchscreens).toEqual([]);
  }).toPass();
  await studio.reload();
  await giveToken(studio, token);
  await studio.getByRole("button", { name: "Set up touch" }).click();
  await expect(glass.locator(".targets .circle")).toBeVisible();
  await glass.touchscreen.tap(275, 576);
  await expect(dialog).toContainText("There is nothing to set up.");
  await context.close();
});
