import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let server;

test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock,twitch");
});

test.afterAll(() => server?.remove());

const screen = {
  format: 1,
  title: "Desk",
  size: { width: 800, height: 480 },
  grid: { columns: 4, rows: 2 },
  theme: "sidegrid/classic",
  pages: [
    { id: "one", title: "First", cards: [] },
    { id: "two", title: "Evening", cards: [] },
  ],
};

test("search leads to a connection and a page by Enter, and asks before what is typed is lost", async ({
  page: studio,
  context,
}) => {
  const token = await server.start();
  const made = await context.request.put(new URL("/api/files/screens/desk", server.display()).href, {
    data: screen,
    headers: { Authorization: `Bearer ${token}`, "If-None-Match": "*" },
  });
  expect(made.status(), await made.text()).toBe(201);
  await studio.goto(server.studio("screens"));
  await giveToken(studio, token);
  await expect(studio.getByRole("button", { name: "New screen" })).toBeVisible();

  const search = studio.getByRole("dialog", { name: "Search" });
  const find = async (words, first) => {
    await studio.keyboard.press("Control+k");
    await search.getByRole("combobox").fill(words);
    await expect(search.getByRole("option").first()).toContainText(first);
    await studio.keyboard.press("Enter");
    await expect(search).toBeHidden();
  };
  await find("connect twitch", "Connect Twitch");
  const details = studio.getByRole("complementary", { name: "Details" });
  const field = details.getByRole("textbox").first();
  await field.fill("something typed");

  // In a text field ? is a sign, and Ctrl+K searches. A page is somewhere else, so the form would go.
  await field.press("?");
  await expect(studio.getByRole("dialog")).toHaveCount(0);
  await find("evening", "Evening");
  const question = studio.getByRole("dialog", { name: "Leave without saving?" });
  await expect(question).toBeVisible();
  await studio.keyboard.press("Control+k");
  await expect(search).toBeHidden();
  await question.getByRole("button", { name: "Stay" }).click();
  await expect(field).toHaveValue("something typed?");
  await find("evening", "Evening");
  await question.getByRole("button", { name: "Leave without saving" }).click();
  await expect(studio).toHaveURL(/#edit\/desk\/two$/);
});
