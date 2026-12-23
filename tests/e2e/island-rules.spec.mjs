import { expect, test } from "@playwright/test";
import { LOOKS } from "../../web/studio/rules/island/looks.ts";
import { READY } from "../../web/studio/rules/island/ready.ts";
import { giveToken, ownServer } from "./server.mjs";

let server;

test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock,timer,media");
});

test.afterAll(() => server?.remove());

const screen = {
  format: 1,
  title: "Desk",
  size: { width: 800, height: 480 },
  grid: { columns: 4, rows: 2 },
  theme: "sidegrid/classic",
  pages: [{ id: "main", title: "Main", cards: [{ id: "clock", widget: "sidegrid/clock", at: [0, 0, 4, 2] }] }],
};

test("what is ready is taken by the server, and one switch has it on a display", async ({ page: studio, context }) => {
  const token = await server.start();
  const api = (method, path, data, headers = {}) =>
    context.request.fetch(new URL(path, server.display()).href, {
      method,
      data,
      headers: { Authorization: `Bearer ${token}`, ...headers },
    });
  const put = async (id, doc) => {
    const made = await api("PUT", `/api/files/screens/${id}`, doc, { "If-None-Match": "*" });
    expect(made.status(), await made.text()).toBe(201);
  };
  await put("all", { ...screen, island: { rules: READY.map(({ rule }) => rule) } });
  for (const { id, look } of LOOKS) await put(`look-${id}`, { ...screen, island: look });
  await put("desk", screen);
  const display = await context.newPage();
  await display.goto(server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  const letIn = await api("POST", "/api/displays/pair", { code, title: "Tablet", screen: "mine/desk" });
  expect(letIn.ok(), await letIn.text()).toBe(true);

  await studio.goto(server.studio("rules/island/desk"));
  await giveToken(studio, token);
  await expect(studio.getByText("For Tablet: it shows this screen.")).toBeVisible();
  // Each of them says itself that it is on, and the island with it.
  await studio.getByRole("switch", { name: "Music", exact: true }).click();
  await studio.getByRole("switch", { name: "Timer", exact: true }).click();
  await expect(studio.getByRole("switch", { name: "Show the island" })).toBeChecked();
  const music = studio.getByLabel("The island on your page");
  await expect(music.getByRole("radio", { name: "Open" })).toBeChecked();
  await studio.getByRole("radio", { name: "Left", exact: true }).click();

  const started = await api("POST", "/api/do", { do: "timer.start", with: { minutes: 5 } });
  expect(started.ok(), await started.text()).toBe(true);
  await expect(display.locator('.island[data-mode="rule"]')).toContainText(/4:5\d|5:00/);
  await expect(studio.getByText("Shown now")).toBeVisible();
  const { island } = await (await api("GET", "/api/files/screens/desk")).json();
  expect(island.edge).toBe("left");
  expect(island.rules.map(({ id }) => id)).toEqual(["ready-timer", "ready-music"]);
});
