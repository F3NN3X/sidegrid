import { mkdirSync, writeFileSync } from "node:fs";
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
  // A 1.x there never was.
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
  await expect(page.getByText("What you made in Sidegrid 1.4 was left alone.")).toBeVisible();
  await press("Begin");
  await expect(step("Your values")).toBeFocused();
  await expect(page.getByRole("table", { name: "Right now" })).toContainText(/\d+:\d+/);
  await press("Next");

  await page.getByRole("radio", { name: "Example bar" }).check();
  const opened = context.waitForEvent("page");
  await press("Open it");
  const display = await opened;
  const shown = page.getByRole("table", { name: "The display" });
  await expect(shown).toContainText("It is on.");
  // For another place another display is chosen, and this one is still to be had.
  await page.getByRole("radio", { name: "Another device" }).click();
  await expect(shown).toHaveCount(0);
  await page.getByRole("radio", { name: "This PC", exact: true }).click();
  await expect(shown.getByRole("button", { name: "Open it", exact: true })).toBeVisible();
  await page.getByRole("radio", { name: "Example bar" }).check();
  await page.getByLabel("The new screen goes on").selectOption("Example bar");
  await expect(shown).toContainText("It is on.");
  await press("Next");
  await expect(page.getByRole("radio", { name: "Quiet clock" })).toBeChecked();
  // Back loses nothing, and lets no second one in.
  await press("Back");
  await expect(page.getByRole("radio", { name: "Example bar" })).toBeChecked();
  await expect(shown).toContainText("It is on.");
  await press("Next");
  await press("Make it");
  await expect(page.getByText("“Quiet clock” is live on Example bar.")).toBeVisible();

  // The hands say it to who can't see them too.
  const clock = display.locator(".stage").getByRole("img", { name: /\d+:\d+/ });
  const minute = () => String(new Date().getMinutes()).padStart(2, "0");
  await expect.poll(async () => (await clock.getAttribute("aria-label")).includes(`:${minute()}`)).toBe(true);
  await press("Back");
  await expect(page.getByRole("button", { name: "Make it" })).toHaveCount(0);
  await press("Next");
  await press("Open it in Edit");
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
  await expect(page.getByRole("heading", { name: "What you made in the preview is here" })).toBeFocused();
  const over = page.waitForResponse((answer) => answer.request().method() === "DELETE" && answer.ok());
  await press("Go to Screens");
  await over;
  await open();
  await expect(page.getByRole("button", { name: "Example bar, settings" })).toBeVisible();
  await expect(page).not.toHaveURL(/first-run/);
});
