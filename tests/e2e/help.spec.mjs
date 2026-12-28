import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let server;

test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock");
});

test.afterAll(() => server?.remove());

const screen = {
  format: 1,
  title: "Desk",
  size: { width: 800, height: 480 },
  grid: { columns: 4, rows: 2 },
  theme: "sidegrid/classic",
  pages: [{ id: "one", title: "First", cards: [{ id: "clock", widget: "sidegrid/clock", at: [0, 0, 2, 2] }] }],
};

test("F1 opens the article for where the user is, and takes nothing away", async ({ page: studio, context }) => {
  const token = await server.start();
  const made = await context.request.put(new URL("/api/files/screens/desk", server.display()).href, {
    data: screen,
    headers: { Authorization: `Bearer ${token}`, "If-None-Match": "*" },
  });
  expect(made.status(), await made.text()).toBe(201);
  await studio.goto(server.studio("sources/connections"));
  await giveToken(studio, token);
  const help = studio.getByRole("complementary", { name: "Help" });
  const search = studio.getByRole("searchbox", { name: "Search sources" });
  await search.fill("tw");
  await studio.keyboard.press("F1");
  await expect(help.getByRole("region", { name: "What you can connect" })).toBeFocused();
  await studio.keyboard.press("Escape");
  await expect(help).toBeHidden();
  await expect(search).toBeFocused();
  await expect(search).toHaveValue("tw");

  await studio.getByRole("navigation", { name: "Sections" }).getByRole("button", { name: "Screens" }).click();
  await expect(studio.getByRole("button", { name: "New screen" })).toBeVisible();
  await studio.keyboard.press("F1");
  await expect(help.getByRole("region", { name: "Displays" })).toBeFocused();

  await studio.goto(server.studio("edit/desk/one"));
  await giveToken(studio, token);
  const clock = studio.locator('button[data-card="clock"]');
  await clock.click();
  await studio.keyboard.press("F1");
  await expect(help.getByRole("heading", { name: "Clock", exact: true })).toBeFocused();
  // In Help the keys are Help's: the card isn't removed, and Escape closes only Help.
  await studio.keyboard.press("Delete");
  await studio.keyboard.press("Escape");
  await expect(help).toBeHidden();
  await expect(clock).toHaveAttribute("aria-pressed", "true");

  // Once it was open, it needs no server.
  await server.kill();
  await studio.keyboard.press("F1");
  await expect(help.getByRole("heading", { name: "Clock", exact: true })).toBeFocused();
});

test("a link in Help asks before it takes a dialog away that is filled in", async ({ page: studio }) => {
  const token = await server.start();
  await studio.goto(server.studio("screens"));
  await giveToken(studio, token);
  const link = studio.getByRole("dialog", { name: "Help" }).getByRole("link", { name: "initial setup" });
  const question = studio.getByRole("dialog", { name: "Leave without saving?" });
  await studio.getByRole("button", { name: "New screen" }).click();
  const form = studio.getByRole("dialog", { name: "New screen" });
  await form.getByLabel("Name").fill("Kitchen");
  await studio.keyboard.press("F1");
  await link.click();
  await question.getByRole("button", { name: "Stay" }).click();
  await expect(form.getByLabel("Name")).toHaveValue("Kitchen");
  // Made, there is nothing to lose any more.
  await form.getByRole("button", { name: "Create screen" }).click();
  await expect(studio).toHaveURL(/#edit\/kitchen/);
  await expect(question).toBeHidden();

  await studio.getByRole("navigation", { name: "Sections" }).getByRole("button", { name: "Screens" }).click();
  await studio.getByRole("button", { name: "Add a display" }).click();
  await studio.getByRole("menuitem", { name: "A browser or another device" }).click();
  await studio.getByRole("dialog", { name: "Add a display" }).getByLabel("Code").fill("ABC");
  await studio.keyboard.press("F1");
  await studio.getByRole("dialog", { name: "Help" }).getByRole("link", { name: "Settings › Network" }).waitFor();
  await studio.evaluate(() => {
    location.hash = "sources";
  });
  await question.getByRole("button", { name: "Leave without saving" }).click();
  await expect(studio).toHaveURL(/#sources/);
});
