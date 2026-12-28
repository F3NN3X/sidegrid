import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

const monitors = [
  { title: "Example 27", width: 2560, height: 1440 },
  { title: "Example bar", width: 1920, height: 480 },
];
let server;

test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock");
});
test.afterAll(() => server?.remove());

test("an empty folder leads to a screen that lives on a display, once", async ({ page, context }) => {
  // An InfoPanel Studio there never was.
  process.env.SIDEGRID_EARLIER_DIR = join(server.folder, "earlier");
  mkdirSync(join(server.folder, "earlier/dev.themely.sidegrid/Dashboard"), { recursive: true });
  const token = await server.start();
  await page.route("**/api/monitors", (route) => route.fulfill({ json: { monitors } }));
  const open = async () => {
    await page.goto("about:blank");
    await page.goto(server.studio().replace("#", ""));
    await giveToken(page, token);
  };
  const step = (name) => page.getByRole("heading", { name: new RegExp(`of 5: ${name}$`) });
  const press = (name) => page.getByRole("button", { name, exact: true }).click();

  await open();
  await expect(step("Welcome to Sidegrid")).toBeFocused();
  await expect(page.getByText("Your InfoPanel Studio files haven't changed.")).toBeVisible();
  await press("Begin");
  await expect(step("Your values")).toBeFocused();
  await expect(page.getByRole("table", { name: "Right now" })).toContainText(/\d+:\d+/);
  await press("Next");

  await page.getByRole("radio", { name: "Example bar" }).check();
  const opened = context.waitForEvent("page");
  await press("Open in browser");
  const display = await opened;
  const shown = page.getByRole("table", { name: "The display" });
  await expect(shown).toContainText("Display active.");
  // For another place another display is chosen, and this one is still to be had.
  await page.getByRole("radio", { name: "Another device" }).click();
  await expect(shown).toHaveCount(0);
  await page.getByRole("radio", { name: "This PC", exact: true }).click();
  await expect(shown.getByRole("button", { name: "Open in browser", exact: true })).toBeVisible();
  await page.getByRole("radio", { name: "Example bar" }).check();
  await page.getByLabel("The new screen goes on").selectOption("Example bar");
  await expect(shown).toContainText("Display active.");
  await press("Next");
  await expect(page.getByRole("radio", { name: "Quiet clock" })).toBeChecked();
  // Back loses nothing, and lets no second one in.
  await press("Back");
  await expect(page.getByRole("radio", { name: "Example bar" })).toBeChecked();
  await expect(shown).toContainText("Display active.");
  await press("Next");
  await press("Create screen");
  await expect(page.getByText("“Quiet clock” is live on Example bar.")).toBeVisible();

  // The hands say it to who can't see them too.
  const clock = display.locator(".stage").getByRole("img", { name: /\d+:\d+/ });
  const minute = () => String(new Date().getMinutes()).padStart(2, "0");
  await expect.poll(async () => (await clock.getAttribute("aria-label")).includes(`:${minute()}`)).toBe(true);
  await press("Back");
  await expect(page.getByRole("button", { name: "Create screen" })).toHaveCount(0);
  await press("Next");
  await press("Edit screen");
  await expect(page).toHaveURL(/#edit\/quiet-clock/);

  const read = async (path) =>
    (await fetch(server.display() + path, { headers: { authorization: `Bearer ${token}` } })).json();
  const { displays } = await read("api/files/displays");
  expect(displays.map(({ title, screen }) => [title, screen])).toEqual([["Example bar", "mine/quiet-clock"]]);
  expect((await read("api/files/screens/quiet-clock")).size).toEqual({ width: 1920, height: 480 });

  await open();
  await expect(page.getByRole("button", { name: "Example bar, settings" })).toBeVisible();
  await expect(step("Welcome to Sidegrid")).toHaveCount(0);

  // As it is after everything was copied from the preview. It is said once.
  writeFileSync(join(server.folder, "state/came.json"), JSON.stringify({ from: "C:\\made up", settled: true }));
  await open();
  await expect(page.getByRole("heading", { name: "Your preview data was copied" })).toBeFocused();
  const over = page.waitForResponse((answer) => answer.request().method() === "DELETE" && answer.ok());
  await press("Go to Screens");
  await over;
  await open();
  await expect(page.getByRole("button", { name: "Example bar, settings" })).toBeVisible();
  await expect(page).not.toHaveURL(/first-run/);
});

test.describe(() => {
  let own;
  // Cargo builds in it, and that can take longer than a test may.
  test.beforeAll(() => {
    test.setTimeout(600_000);
    own = ownServer("clock");
  });
  test.afterAll(() => own?.remove());

  test("in the app the chosen monitor gets one window display", async ({ page }) => {
    const token = await own.start();
    const seen = monitors.map((one, i) => ({ ...one, path: `made-up-${i}`, main: i === 0, shared: false }));
    await page.route("**/api/monitors", (route) => route.fulfill({ json: { monitors: seen } }));
    await page.addInitScript("window.__TAURI_INTERNALS__ = { invoke: async () => {} }");
    await page.goto(own.studio("first-run"));
    await giveToken(page, token);
    const press = (name) => page.getByRole("button", { name, exact: true }).click();
    const kept = () => JSON.parse(readFileSync(join(own.folder, "state/displays.json"), "utf8")).displays;

    await press("Begin");
    await press("Next");
    await press("Show here");
    const shown = page.getByRole("table", { name: "The display" });
    await expect(shown).toContainText("Opening display window…");
    // Another monitor before the screen is made: the same window goes there.
    await page.getByRole("radio", { name: "Example bar" }).check();
    await press("Show here");
    await expect(shown).toContainText("Opening display window…");
    await press("Next");
    await press("Create screen");
    await expect(page.getByRole("heading", { name: /of 5: Ready$/ })).toBeFocused();

    await expect
      .poll(() => kept().map(({ title, kind, path, screen }) => [title, kind, path, screen]))
      .toEqual([["Example bar", "window", "made-up-1", "mine/quiet-clock"]]);

    // Once more: what a display shows by now is somebody's own, and stays until they say otherwise.
    await page.goto(own.studio("screens"));
    await page.goto(own.studio("first-run"));
    await page.reload();
    await giveToken(page, token);
    await press("Begin");
    await press("Next");
    await page.getByRole("radio", { name: "Example bar" }).check();
    await press("Replace screen");
    await expect(shown).toContainText("will show your new screen");
    // It was meant for that monitor only.
    await page.getByRole("radio", { name: "Example 27" }).check();
    await expect(page.getByRole("button", { name: "Show here" })).toBeVisible();
    await page.getByRole("radio", { name: "Example bar" }).check();
    await expect(page.getByRole("button", { name: "Replace screen" })).toBeVisible();
    await press("Next");
    await press("Create screen");
    await expect(page.getByRole("heading", { name: /of 5: Ready$/ })).toBeFocused();
    expect(kept().map(({ title, screen }) => [title, screen])).toEqual([["Example bar", "mine/quiet-clock"]]);
  });
});

test.describe(() => {
  let own;
  test.beforeAll(() => {
    test.setTimeout(600_000);
    own = ownServer("clock,sensor-api");
  });
  test.afterAll(() => own?.remove());

  test("the values are shown also while nobody can say what is connected", async ({ page }) => {
    const token = await own.start();
    await page.route("**/api/connections", (route) => route.abort());
    await page.goto(own.studio("first-run"));
    await giveToken(page, token);
    await page.getByRole("button", { name: "Begin", exact: true }).click();
    await expect(page.getByRole("radio", { name: "Rust Panel" })).toBeEnabled();
    await expect(page.getByRole("radio", { name: "InfoPanel 2" })).toBeDisabled();
  });
});
