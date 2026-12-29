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

const pullOut = (port = "one") => {
  for (const end of ["jsonl", "next", "usb"]) rmSync(join(plugged, `${port}.${end}`), { force: true });
};
function put(name, lines) {
  writeFileSync(join(folder, "made"), `${lines.join("\n")}\n`);
  renameSync(join(folder, "made"), join(plugged, name));
}
/** The descriptor of a real one. */
const head = () => readFileSync("crates/sidegrid-touch/recordings/tap.jsonl", "utf8").split("\n")[0];
/** Nobody touches it yet. */
const plugIn = (port = "one") => put(`${port}.jsonl`, [head()]);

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

/** It is touched here once, from now on. Only what is shown by then can be meant by it. */
function touchedAt(fingers, port = "one") {
  const frames = [...Array(8).fill(fingers), []];
  const lines = frames.map((all, i) => JSON.stringify({ t_ms: 100 + i * 12, report: report(all) }));
  put(`${port}.next`, [head(), ...lines]);
}

const display = { id: "bar", title: "Bar", kind: "page", dots: true };
const files = () => `${new URL(server.display()).origin}/api/files/displays`;
/** The displays there are. Each test says it, so none needs another one. */
async function displaysAre(request, displays) {
  const headers = { Authorization: `Bearer ${token}` };
  const etag = (await request.get(files(), { headers })).headers().etag;
  const made = await request.put(files(), {
    headers: { ...headers, ...(etag ? { "If-Match": etag } : { "If-None-Match": "*" }) },
    data: { format: 1, displays },
  });
  expect(made.ok(), await made.text()).toBe(true);
}

test("a touchscreen is set up from the first touch to the last, and what goes wrong on the way counts for nothing", async ({
  page: glass,
  context,
}) => {
  // Each touch has a touchscreen plugged in anew.
  test.setTimeout(240_000);
  const { origin } = new URL(server.display());
  const headers = { Authorization: `Bearer ${token}` };
  await displaysAre(glass.request, [display]);
  const panel = async () => (await (await glass.request.get(files(), { headers })).json()).displays[0].panel;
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
  const goOn = studio.getByRole("button", { name: "Resume setup" });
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
  plugIn();
  await says("1 of 2");
  // It lies there turned by half, so a finger at the left is told as one at the right.
  touchedAt([
    [0.85, 0.8],
    [0.5, 0.5],
  ]);
  await says("1 of 2. Use one finger at a time.");
  /** One touch after the other: it is unplugged in between, which both say too. */
  const touch = async (x, y) => {
    pullOut();
    await says("Touchscreen not found");
    plugIn();
    // Until the display shows again what to touch, a touch is meant for nothing.
    await expect(targets).not.toContainText("Touchscreen not found");
    touchedAt([[x, y]]);
  };
  await touch(0.84, 0.81);
  await says("2 of 2");

  // The display's page is closed in the middle, and is there again.
  await glass.goto("about:blank");
  await expect(dialog).toContainText("isn't open now");
  // It can be opened from here, and this goes on after that.
  await dialog.getByRole("button", { name: "In Rust Panel" }).click();
  await expect(dialog).toContainText("Generate address");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toContainText("isn't open now");
  await glass.goto(own);
  await says("2 of 2");
  await expect(dialog).not.toContainText("isn't open now");
  await touch(0.14, 0.79);
  await says("1 of 4");
  await expect.poll(panel).toEqual({ port: "one", usb: "0000:0000", turn: 180 });

  // Another window of the studio does it only when it is told to, and then the first one stops.
  const other = await (await studio.context().browser().newContext()).newPage();
  await other.goto(server.studio("screens/display/bar"));
  await giveToken(other, token);
  // Nobody told this one that it isn't through, and what is saved so far is right as it is.
  await other.getByRole("button", { name: "Recalibrate" }).click();
  await expect(other.getByRole("dialog")).toContainText("in another window of the studio");
  await says("1 of 4");
  await other.getByRole("button", { name: "Continue here" }).click();
  await expect(other.getByRole("dialog")).toContainText("1 of 4");
  await expect(dialog).toContainText("in another window of the studio");
  await other.context().close();
  await dialog.getByRole("button", { name: "Continue here" }).click();
  await says("1 of 4");

  // The studio's part is closed too, and it goes on there.
  await close();
  await expect(studio.getByRole("button", { name: "Touch setup incomplete" })).toBeVisible();
  await goOn.click();
  await says("1 of 4");
  await touch(0.92, 0.88);
  await says("2 of 4");
  await touch(0.92, 0.88);
  await says("2 of 4. Tap the current circle, not the previous position");
  await touch(0.12, 0.88);
  await says("3 of 4");
  await touch(0.12, 0.08);
  await says("4 of 4");
  await touch(0.92, 0.08);
  await says("Press the button");
  // Now the glass and the display are one: the middle of the button is found by what was worked out.
  const at = (circle, from, to) => from + ((to - from) * (circle - 0.1)) / 0.8;
  await touch(at(0.8, 0.92, 0.12), at(0.8, 0.88, 0.08));
  await says("Touch missed the button");
  // Closed at the last step, it goes on at that one.
  await close();
  await studio.getByRole("button", { name: "Recalibrate" }).click();
  await says("Press the button");
  await touch(at(0.35, 0.92, 0.12), at(0.62, 0.88, 0.08));
  await says("Touch works");
  await dialog.getByRole("button", { name: "Done" }).click();
  await expect(targets).toHaveCount(0);
  await expect.poll(async () => (await panel()).points.map((point) => point.at)).toHaveLength(4);
  await expect(studio.getByText("Touchscreen connected")).toBeVisible();

  // Pulled out, the display says it itself after a moment, and its card too, which leads to its touch.
  const gone = glass.locator("aside").getByText(/^Touchscreen disconnected since \d+.\d+.*\. Check its USB cable\.$/);
  await expect(studio.getByRole("button", { name: "Touch works" })).toBeVisible();
  await expect(gone).toHaveCount(0);
  pullOut();
  await expect(gone).toBeVisible();
  await studio.getByLabel("Details").getByRole("button", { name: "Close" }).click();
  await studio.getByRole("button", { name: "Touchscreen not found" }).click();
  await expect(studio.getByText(/^Touchscreen disconnected since/)).toBeInViewport();
  plugIn();
  await expect(gone).toHaveCount(0);
  await expect(studio.getByText("Touchscreen connected")).toBeVisible();
  // One that works is taken off only after a yes.
  await studio.getByRole("button", { name: "Remove touch setup" }).click();
  await expect(studio.getByText("keeps the USB driver")).toBeVisible();
  await studio.getByRole("button", { name: "Keep" }).click();
  expect((await panel()).turn).toBe(180);

  // In another socket it is only asked whether it is that one, and everything that was set up stays.
  const before = await panel();
  for (const [from, to] of [
    ["one", "two"],
    ["two", "one"],
  ]) {
    pullOut(from);
    plugIn(to);
    await expect(studio.getByText("is plugged in somewhere else now")).toBeVisible();
    expect((await panel()).port).toBe(from);
    await studio.getByRole("button", { name: "Use this device" }).click();
    await expect.poll(panel).toEqual({ ...before, port: to });
    await expect(studio.getByText("Touchscreen connected")).toBeVisible();
  }
  // Another one in the same socket isn't read as the one that was set up.
  pullOut();
  await expect(gone).toBeVisible();
  put("one.usb", ["1234:ABCD"]);
  plugIn();
  await expect(studio.getByText("Another touchscreen is plugged in where the one of this display was")).toBeVisible();
  await expect(glass.locator("aside")).toContainText("Another touchscreen is plugged in there. Set up touch again.");
  await setUp.click();
  await says("1 of 2");
  await close();
  expect(await panel()).toEqual(before);
  pullOut();
  await expect(gone).toBeVisible();
  plugIn();
  await expect(studio.getByText("Touchscreen connected")).toBeVisible();

  // Back to Windows: with a no all stays as it is, and with a yes the display has it no more.
  const back = studio.getByRole("button", { name: "Restore Windows driver" });
  await back.click();
  await dialog.getByRole("button", { name: "Restore driver" }).click();
  await expect(dialog).toContainText("Permission denied or prompt expired");
  expect((await panel()).turn).toBe(180);
  await studio.evaluate(() => {
    window.answer = "done";
  });
  await dialog.getByRole("button", { name: "Retry" }).click();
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
  await displaysAre(glass.request, [display]);
  const { origin } = new URL(server.display());
  const given = await glass.request.post(`${origin}/api/displays/bar/address`, { headers });
  await glass.goto(`${server.display()}#${(await given.json()).key}`);
  // Before the studio looks: what the set-up begins with is what was there then.
  pullOut();
  plugIn("a");
  plugIn("b");
  const studio = await context.newPage();
  await studio.setViewportSize({ width: 1280, height: 800 });
  await studio.goto(server.studio("screens/display/bar"));
  await giveToken(studio, token);
  const dialog = studio.getByRole("dialog");
  await studio.getByRole("button", { name: "Set up touch" }).click();
  await expect(dialog).toContainText("There are 2 touchscreens. Sidegrid reads all of them");
  await expect(glass.locator(".targets .circle")).toBeVisible();
  // One touch is enough, whichever of them it is on. From then on a touch on the other one is none.
  touchedAt([[0.15, 0.2]], "b");
  await expect(dialog).toContainText("2 of 2");
  touchedAt([[0.85, 0.2]], "a");
  await studio.waitForTimeout(1000);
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
  await expect(dialog).toContainText("No setup needed.");
  await context.close();
});

test("a touchscreen goes from one display to another once that one is through, and then the first one can be rid of it", async ({
  browser,
}) => {
  test.setTimeout(240_000);
  const headers = { Authorization: `Bearer ${token}` };
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
  const { origin } = new URL(server.display());
  const { request } = context;
  const corners = [
    [0, 0],
    [1, 0],
    [1, 1],
    [0, 1],
  ];
  const old = { port: "one", turn: 90, points: corners.map((at) => ({ touch: at, at })) };
  await displaysAre(request, [
    { ...display, panel: old },
    { ...display, id: "side", title: "Side" },
  ]);
  const panels = async () =>
    (await (await request.get(files(), { headers })).json()).displays.map(({ panel }) => panel);
  /** The page of a display. */
  const opened = async (id) => {
    const given = await request.post(`${origin}/api/displays/${id}/address`, { headers });
    const page = await context.newPage();
    await page.goto(`${server.display()}#${(await given.json()).key}`);
    return page;
  };
  plugIn();
  const [bar, side] = [await opened("bar"), await opened("side")];
  const studio = await context.newPage();
  await studio.goto(server.studio("screens/display/side"));
  await giveToken(studio, token);
  await expect(studio.getByRole("button", { name: "Touch works" })).toBeVisible();
  const dialog = studio.getByRole("dialog");
  await studio.getByRole("button", { name: "Set up touch" }).click();
  await dialog.getByRole("button", { name: "Nothing happens" }).click();
  await expect(dialog).toContainText("The only touchscreen is assigned to “Bar”");
  await dialog.getByRole("button", { name: "Reassign from Bar" }).click();
  await expect(dialog).toContainText("1 of 2");
  const touch = async (at, says) => {
    pullOut();
    await expect(side.locator(".targets")).toContainText("Touchscreen not found");
    plugIn();
    await expect(side.locator(".targets")).not.toContainText("Touchscreen not found");
    touchedAt([at]);
    await expect(dialog).toContainText(says);
  };
  await touch([0.15, 0.2], "2 of 2");
  await touch([0.85, 0.2], "1 of 4");
  await touch([0.1, 0.1], "2 of 4");
  await touch([0.9, 0.1], "3 of 4");
  await touch([0.9, 0.9], "4 of 4");
  await touch([0.1, 0.9], "Press the button");
  // The other one waits for it meanwhile, and says nothing of a cable.
  await expect(bar.locator("aside")).not.toContainText("Touchscreen");
  // Its numbers were written down when it was seen to work.
  expect(await panels()).toEqual([{ ...old, usb: "0000:0000" }, undefined]);
  await touch([0.35, 0.62], "Touch works");
  await expect.poll(panels).toMatchObject([undefined, { port: "one", turn: 0 }]);
  await dialog.getByRole("button", { name: "Done" }).click();
  // The server hears of the end a moment later. A window that is closed before that leaves the set-up to run out by itself.
  await expect(side.locator(".targets")).toHaveCount(0);
  await studio.getByRole("button", { name: "Remove touch setup" }).click();
  await studio.getByRole("button", { name: "Remove setup", exact: true }).click();
  await expect.poll(panels).toEqual([undefined, undefined]);
  pullOut();
  await context.close();
});

test("one that is plugged in where another display had a different one takes the place, and nothing is held up", async ({
  browser,
}) => {
  test.setTimeout(240_000);
  const headers = { Authorization: `Bearer ${token}` };
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
  const { origin } = new URL(server.display());
  const { request } = context;
  const corners = [
    [0, 0],
    [1, 0],
    [1, 1],
    [0, 1],
  ];
  const points = corners.map((at) => ({ touch: at, at }));
  const old = { port: "one", usb: "1234:ABCD", turn: 0, points };
  const moves = { port: "two", usb: "0000:0000", turn: 0, points };
  const side = { ...display, id: "side", title: "Side" };
  await displaysAre(request, [
    { ...display, panel: old },
    { ...side, panel: moves },
  ]);
  const now = async () => (await (await request.get(files(), { headers })).json()).displays;
  const panels = async () => (await now()).map(({ panel }) => panel);
  pullOut();
  plugIn();
  const given = await request.post(`${origin}/api/displays/side/address`, { headers });
  const glass = await context.newPage();
  await glass.goto(`${server.display()}#${(await given.json()).key}`);
  const studio = await context.newPage();
  await studio.goto(server.studio("screens/display/side"));
  await giveToken(studio, token);
  await expect(studio.getByText("“Bar” used another touchscreen on that port.")).toBeVisible();
  await studio.getByRole("button", { name: "Use this device" }).click();
  await expect.poll(panels).toEqual([undefined, { ...moves, port: "one" }]);

  // The same from the first circle on: the other display keeps what it had until the last step.
  const { panel: _, ...open } = (await now())[1];
  await displaysAre(request, [{ ...display, panel: old }, open]);
  await expect(studio.getByRole("button", { name: "Set up touch" })).toBeVisible();
  await studio.getByRole("button", { name: "Set up touch" }).click();
  const dialog = studio.getByRole("dialog");
  await expect(dialog).toContainText("1 of 2");
  await expect(dialog).toContainText("“Bar” used another touchscreen on that port.");
  for (const [at, says] of [
    [[0.15, 0.2], "2 of 2"],
    [[0.85, 0.2], "1 of 4"],
    [[0.1, 0.1], "2 of 4"],
    [[0.9, 0.1], "3 of 4"],
    [[0.9, 0.9], "4 of 4"],
    [[0.1, 0.9], "Press the button"],
    [[0.35, 0.62], "Touch works"],
  ]) {
    expect(await panels()).toEqual([old, undefined]);
    pullOut();
    await expect(glass.locator(".targets")).toContainText("Touchscreen not found");
    plugIn();
    await expect(glass.locator(".targets")).not.toContainText("Touchscreen not found");
    touchedAt([at]);
    await expect(dialog).toContainText(says);
  }
  await expect.poll(panels).toMatchObject([undefined, { port: "one", usb: "0000:0000", turn: 0 }]);
  await dialog.getByRole("button", { name: "Done" }).click();

  // What the server refuses is taken back, and the next change is saved.
  await studio.route("**/api/files/displays", async (route) => {
    if (route.request().method() !== "PUT") return route.fallback();
    const doc = route.request().postDataJSON();
    const panel = { ...moves, port: "three" };
    await route.continue({ postData: { ...doc, displays: doc.displays.map((one) => ({ ...one, panel })) } });
  });
  pullOut();
  plugIn("two");
  await studio.getByRole("button", { name: "Use this device" }).click();
  await expect(studio.getByText("Nothing was changed, because it can't be saved")).toBeVisible();
  await studio.unroute("**/api/files/displays");
  await studio.getByRole("switch", { name: "Island" }).click();
  await expect.poll(async () => (await now())[1].island).toBe(false);
  expect((await panels())[1].port).toBe("one");
  pullOut("two");
  await context.close();
});

test("touch by hand, the switch for all of it, the list in Settings, and a display that shows its name", async ({
  browser,
}) => {
  test.setTimeout(240_000);
  const headers = { Authorization: `Bearer ${token}` };
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
  const { origin } = new URL(server.display());
  const { request } = context;
  const points = [
    [0, 0],
    [1, 0],
    [1, 1],
    [0, 1],
  ].map((at) => ({ touch: at, at }));
  const panel = { port: "one", usb: "0000:0000", turn: 0, points };
  await displaysAre(request, [
    { ...display, panel },
    { ...display, id: "side", title: "Side" },
  ]);
  const now = async () => (await (await request.get(files(), { headers })).json()).displays[0].panel;
  pullOut();
  plugIn();
  // Nobody ever said that this one is a touchscreen.
  put("two.usb", ["1234:ABCD"]);
  plugIn("two");
  const given = await request.post(`${origin}/api/displays/bar/address`, { headers });
  const glass = await context.newPage();
  await glass.goto(`${server.display()}#${(await given.json()).key}`);
  const studio = await context.newPage();
  await studio.goto(server.studio("screens/display/bar"));
  await giveToken(studio, token);
  await expect(studio.getByText("Touchscreen connected")).toBeVisible();

  // The circles were touched while it lay as it did.
  await studio.getByText("Manual adjustment", { exact: true }).click();
  await studio.getByRole("radio", { name: "90°" }).click();
  await expect.poll(now).toEqual({ port: "one", usb: "0000:0000", turn: 90 });
  await expect(studio.getByText("Calibration cleared.")).toBeVisible();
  await expect(studio.getByRole("button", { name: "Recalibrate" })).toBeVisible();
  await studio.getByRole("button", { name: "Undo", exact: true }).click();
  await expect.poll(now).toEqual(panel);
  await studio.getByRole("button", { name: "Four-point calibration only" }).click();
  const dialog = studio.getByRole("dialog");
  await expect(dialog).toContainText("1 of 4");
  for (const [at, says] of [
    [[0.12, 0.1], "2 of 4"],
    [[0.92, 0.1], "3 of 4"],
    [[0.92, 0.9], "4 of 4"],
    [[0.12, 0.9], "Press the button"],
    [[0.37, 0.62], "The four touches fit each other to 1 px."],
  ]) {
    expect(await now()).toEqual(panel);
    pullOut();
    await expect(glass.locator(".targets")).toContainText("Touchscreen not found");
    plugIn();
    await expect(glass.locator(".targets")).not.toContainText("Touchscreen not found");
    touchedAt([at]);
    await expect(dialog).toContainText(says);
  }
  await dialog.getByRole("button", { name: "Done" }).click();
  await expect.poll(async () => (await now()).points[0].touch[0]).toBeCloseTo(0.12);

  // In Settings, as in the app. What Windows is asked is only an answer here.
  const settings = await context.newPage();
  await settings.addInitScript(() => {
    window.asked = [];
    window.__TAURI_INTERNALS__ = {
      invoke: async (command, given) => {
        window.asked.push([command, given]);
        return command === "give_back_touchscreen" ? "done" : undefined;
      },
    };
  });
  await settings.goto(server.studio("touch").replace("#", "?window=settings#"));
  await giveToken(settings, token);
  const row = (text) =>
    settings.getByRole("table", { name: "Touchscreens on this PC" }).getByRole("row", { name: text });
  const its = row("socket one");
  await expect(its).toContainText("“Bar” has it. Touchscreen connected");
  const reads = settings.getByRole("switch", { name: "Read touchscreens over USB" });
  await reads.click();
  await expect(its).toContainText("USB touch disabled");
  await expect(studio.getByText("USB touch disabled")).toBeVisible();
  // Nobody has to do anything, so neither the card nor the display warns.
  await expect(studio.getByRole("button", { name: /^Touch(screen| works| needs)/ })).toHaveCount(0);
  await studio.getByRole("button", { name: "Recalibrate" }).click();
  await expect(dialog).toContainText("to reconnect touchscreens and resume setup");
  await expect(glass.locator(".targets")).toContainText("USB touch disabled");
  await reads.click();
  await expect(dialog).toContainText("1 of 2");
  await dialog.getByRole("button", { name: "Close", exact: true }).last().click();
  await expect(studio.getByText("Touchscreen connected")).toBeVisible();
  await expect(glass.locator("aside")).toHaveText("");

  // It names itself, over everything and only for a moment, also when it is dark.
  await studio.getByRole("slider", { name: "Brightness" }).fill("0");
  await expect(glass.locator(".veil")).toHaveCSS("opacity", "1");
  await studio.getByRole("button", { name: "Identify display", exact: true }).click();
  await expect(glass.locator(".name")).toHaveText("Bar");
  await expect(glass.locator(".name")).toHaveCount(0);
  // A touch ends it, by the mouse as over USB, and nothing else hears of it: neither what is under it nor the server.
  await glass.evaluate(() => {
    window.heard = [];
    for (const name of ["pointerdown", "pointerup", "click"])
      document.addEventListener(name, () => window.heard.push(name), { capture: true });
  });
  const told = [];
  glass.on("request", (request) => told.push(new URL(request.url()).pathname));
  const names = studio.getByRole("button", { name: "Identify displays" });
  await names.click();
  await expect(glass.locator(".name")).toHaveText("Bar");
  await glass.mouse.click(300, 200);
  await expect(glass.locator(".name")).toHaveCount(0, { timeout: 1000 });
  await names.click();
  await expect(glass.locator(".name")).toHaveText("Bar");
  touchedAt([[0.5, 0.5]]);
  await expect(glass.locator(".name")).toHaveCount(0, { timeout: 2000 });
  // Until that finger is up too.
  await glass.waitForTimeout(500);
  expect(await glass.evaluate(() => window.heard)).toEqual([]);
  expect(told).not.toContain("/api/touch");
  await glass.mouse.click(300, 200);
  await expect.poll(() => glass.evaluate(() => window.heard)).toEqual(["pointerdown", "pointerup", "click"]);
  await expect.poll(() => told).toContain("/api/touch");

  // One that no display has any more can still go back. Something else with that driver is never offered for it.
  await its.getByRole("button", { name: "Take it off “Bar”" }).click();
  await its.getByRole("button", { name: "Remove setup", exact: true }).click();
  await expect(its).toContainText("Unassigned");
  await expect.poll(now).toBeUndefined();
  await expect(row("socket two")).toContainText("check whether this is a touchscreen");
  await expect(row("socket two").getByRole("button", { name: "Restore Windows driver" })).toHaveCount(0);
  await its.getByRole("button", { name: "Restore Windows driver" }).click();
  await settings.getByRole("dialog").getByRole("button", { name: "Restore driver" }).click();
  await expect(settings.getByRole("dialog")).toContainText("again.");
  await settings.getByRole("dialog").getByRole("button", { name: "Done" }).click();
  await its.getByRole("button", { name: "Set up touch on…" }).click();
  await settings.getByRole("menuitem", { name: "Side" }).click();
  const asked = await settings.evaluate(() => window.asked);
  expect(asked).toContainEqual(["give_back_touchscreen", { usb: "0000:0000" }]);
  expect(asked).toContainEqual(["open_place", { place: "screens/display/side/set-up" }]);
  pullOut();
  pullOut("two");
  await context.close();
});

test("a display goes to the monitor that is there in place of its own, and then what no longer fits is asked about", async ({
  page: studio,
}) => {
  pullOut();
  plugIn();
  const { request } = studio;
  const headers = { Authorization: `Bearer ${token}` };
  const { origin } = new URL(server.display());
  const monitor = (title, path, more) => ({
    title,
    path,
    main: false,
    shared: false,
    width: 2560,
    height: 720,
    ...more,
  });
  const main = monitor("Example main", "main", { main: true });
  const old = monitor("Example bar", "old", { width: 1920, height: 550 });
  const other = monitor("Example wide", "new");
  const third = monitor("Example third", "third", { width: 1920, height: 550 });
  const corners = [
    [0, 0],
    [1, 0],
    [1, 1],
    [0, 1],
  ];
  const panel = { port: "one", usb: "0000:0000", turn: 90, points: corners.map((at) => ({ touch: at, at })) };
  const desk = { ...display, id: "desk", title: "Desk", kind: "window", monitor: old.title, path: old.path, panel };
  const screen = {
    ...{
      format: 1,
      title: "Desk screen",
      theme: "sidegrid/classic",
      size: { width: 1920, height: 550 },
      grid: { columns: 12, rows: 4 },
    },
    pages: [{ id: "main", title: "Main", cards: [] }],
  };
  const put = await request.put(`${origin}/api/files/screens/desk`, {
    headers: { ...headers, "If-None-Match": "*" },
    data: screen,
  });
  expect(put.ok(), await put.text()).toBe(true);
  await displaysAre(request, [{ ...desk, screen: "mine/desk", brightness: 70 }]);
  const now = async (what) => (await request.get(`${origin}/api/files/${what}`, { headers })).json();
  const first = async () => (await now("displays")).displays[0];

  let monitors = { monitors: [main, other], remote: true };
  await studio.route("**/api/monitors", (route) => route.fulfill({ json: monitors }));
  await studio.addInitScript(() => {
    window.asking = 0;
    const own = window.fetch;
    window.fetch = (...what) => {
      window.asking++;
      return own(...what).finally(() => window.asking--);
    };
  });
  const began = Date.now();
  await studio.clock.install({ time: began });
  await studio.goto(server.studio("screens"));
  await giveToken(studio, token);
  await expect(studio.getByText("Desk screen").first()).toBeVisible();
  // From here on it looks only when the test says so: not between a change and the press that is to meet it.
  // Later than this test may last, so that moment can't have passed yet.
  await studio.clock.pauseAt(began + 120_000);
  const use = studio.getByRole("button", { name: "Use it for “Desk”" });
  const minute = async () => {
    // One look after the other, as the real ones are. Two parts of the page look, and none may still wait for its answer when the test
    // changes the monitors: it would hear of that before the press that is to meet it, and take the button away.
    for (let i = 0; i < 22; i++) {
      await studio.clock.runFor(3000);
      await expect.poll(() => studio.evaluate(() => window.asking), { intervals: [10] }).toBe(0);
    }
  };
  // Over Remote Desktop there are others for a while, and one of several isn't known.
  await minute();
  await expect(use).toHaveCount(0);
  monitors = { monitors: [main, other, third] };
  await minute();
  await expect(use).toHaveCount(0);
  // It isn't asked at once, for its own may only be off for a moment.
  monitors = { monitors: [main, other] };
  await studio.clock.runFor(6000);
  await expect(use).toHaveCount(0);
  await minute();
  await expect(use).toBeVisible();
  // Just now something else shows the same picture as the new one.
  monitors = { monitors: [main, { ...other, shared: true }] };
  await use.click();
  await expect(studio.getByText("Monitor settings changed")).toBeVisible();
  await studio.clock.resume();
  monitors = { monitors: [main, other] };
  await minute();
  await expect(use).toBeVisible();
  expect(await first()).toMatchObject({ path: "old" });
  await use.click();

  const dialog = studio.getByRole("dialog");
  await expect(dialog).toContainText("“Desk screen” is made for 1920 × 550");
  expect(await first()).toMatchObject({
    path: "new",
    monitor: "Example wide",
    screen: "mine/desk",
    brightness: 70,
    panel,
  });
  await dialog.getByRole("button", { name: "Resize…" }).click();
  await dialog.getByRole("button", { name: "Resize", exact: true }).click();
  await expect(dialog).toContainText("Touch was set up for another panel.");
  expect((await now("screens/desk")).size).toEqual({ width: 2560, height: 720 });
  await dialog.getByRole("button", { name: "Set up touch" }).click();
  // As if nothing were set up, and what was stays until this is through.
  await expect(dialog).toContainText("1 of 2");
  expect(await first()).toMatchObject({ panel });
  await dialog.getByRole("button", { name: "Close", exact: true }).last().click();

  // A no is for good, also after the studio was closed.
  monitors = { monitors: [main, third] };
  await minute();
  const no = studio.getByRole("button", { name: "Different monitor" });
  await no.click();
  await studio.reload();
  await giveToken(studio, token);
  await expect(studio.getByText("Desk screen").first()).toBeVisible();
  await minute();
  await expect(no).toHaveCount(0);

  // The new one was added as a display of its own: the old one takes its place, with the touch that was set up there.
  const { panel: _, ...bare } = desk;
  await displaysAre(request, [bare, { ...desk, id: "side", title: "Side", path: "new", monitor: other.title }]);
  monitors = { monitors: [main, other] };
  await studio.goto(server.studio("screens/display/desk"));
  await giveToken(studio, token);
  await studio.getByRole("button", { name: "Another monitor" }).click();
  await dialog.getByRole("radio", { name: "Example wide" }).check();
  await expect(dialog).toContainText("“Side” is on this monitor now. It leaves it to “Desk”, with the touch");
  await dialog.getByRole("button", { name: "Open on monitor" }).click();
  await expect(dialog).toHaveCount(0);
  const [mine, side] = (await now("displays")).displays;
  expect(mine).toMatchObject({ id: "desk", path: "new", panel });
  expect(side).toEqual({ id: "side", title: "Side", kind: "page", dots: true });
});
