import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

let server;

test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock,timer");
});

test.afterAll(() => server?.remove());

const screen = {
  format: 1,
  title: "Desk",
  size: { width: 800, height: 480 },
  grid: { columns: 4, rows: 2 },
  theme: "sidegrid/classic",
  pages: [
    { id: "main", title: "Main", cards: [{ id: "clock", widget: "sidegrid/clock", at: [0, 0, 4, 2] }] },
    { id: "tea", title: "Tea", cards: [{ id: "timer", widget: "sidegrid/timer", at: [0, 0, 4, 2] }] },
  ],
  pinned: [{ id: "rail", edge: "left", size: 64, rail: [{ pages: true }] }],
};

test("a rule is made, a value changes, and the display shows the page and goes back", async ({
  page: studio,
  context,
}) => {
  const token = await server.start();
  const api = (method, path, data, headers = {}) =>
    context.request.fetch(new URL(path, server.display()).href, {
      method,
      data,
      headers: { Authorization: `Bearer ${token}`, ...headers },
    });
  const made = await api("PUT", "/api/files/screens/desk", screen, { "If-None-Match": "*" });
  expect(made.status(), await made.text()).toBe(201);
  const display = await context.newPage();
  await display.goto(server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  const letIn = await api("POST", "/api/displays/pair", { code, title: "Tablet", screen: "mine/desk" });
  expect(letIn.ok(), await letIn.text()).toBe(true);
  const shows = (name) =>
    expect(display.getByRole("button", { name, exact: true })).toHaveAttribute("aria-current", "page");
  await shows("Main");

  await studio.goto(server.studio("rules"));
  await giveToken(studio, token);
  await studio.getByRole("button", { name: "New rule" }).click();
  await studio.getByRole("button", { name: "Choose a value" }).click();
  await studio.getByRole("combobox", { name: "Search the values" }).fill("timer.state");
  await studio.keyboard.press("Enter");
  await studio.getByLabel("Word").selectOption("running");
  await studio.getByRole("radio", { name: "Tea" }).click();
  await studio.getByRole("button", { name: "Add the rule" }).click();
  await expect(studio.getByText("Not true now")).toBeVisible();

  // Tried out: on the display, which says so, and back by a press here.
  await studio.getByRole("button", { name: "Try Tea on a display" }).click();
  await shows("Tea");
  await expect(display.getByText("Tea is only tried out")).toBeVisible();
  await studio.getByRole("button", { name: "Go back now" }).click();
  await shows("Main");

  const timer = (what) => api("POST", "/api/do?display=tablet", { do: `timer.${what}`, with: {} });
  const started = await api("POST", "/api/do", { do: "timer.start", with: { minutes: 5 } });
  expect(started.ok(), await started.text()).toBe(true);
  await shows("Tea");
  await expect(studio.getByText("Shown now")).toBeVisible();
  const stopped = await timer("stop");
  expect(stopped.ok(), await stopped.text()).toBe(true);
  await shows("Main");
  await expect(studio.getByText("Not true now")).toBeVisible();
});
