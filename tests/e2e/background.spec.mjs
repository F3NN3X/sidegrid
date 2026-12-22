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
  pages: [
    {
      id: "one",
      title: "First",
      cards: [{ id: "day", widget: "sidegrid/value", at: [0, 0, 2, 2], settings: { value: "clock.day" } }],
      background: { color: "#102030" },
    },
  ],
};

test("a picture from this PC is behind a page on a display, and an address that is refused changes nothing", async ({
  page: studio,
  context,
}) => {
  test.setTimeout(120_000);
  const token = await server.start();
  const api = (method, path, more = {}) =>
    context.request.fetch(new URL(path, server.display()).href, {
      ...more,
      method,
      headers: { Authorization: `Bearer ${token}`, ...more.headers },
    });
  const made = await api("PUT", "/api/files/screens/desk", { data: screen, headers: { "If-None-Match": "*" } });
  expect(made.status(), await made.text()).toBe(201);
  const backNow = async () => (await (await api("GET", "/api/files/screens/desk")).json()).pages[0].background;
  // One browser is one display.
  const display = await (await context.browser().newContext()).newPage();
  await display.goto(server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  const letIn = await api("POST", "/api/displays/pair", { data: { code, title: "Desk", screen: "mine/desk" } });
  expect(letIn.ok(), await letIn.text()).toBe(true);
  const own = display.locator(".back > .own");
  await expect(own).toHaveCSS("background-color", "rgb(16, 32, 48)");

  await studio.goto(server.studio("edit/desk/one"));
  await giveToken(studio, token);
  const group = studio.getByRole("region", { name: "Background" });
  await group.getByRole("radio", { name: "Picture" }).click();
  const dialog = studio.getByRole("dialog", { name: "Behind First" });

  // Refused by the server before it asks anybody: the name leads nowhere outside a home.
  await dialog.getByRole("radio", { name: "Address" }).click();
  await dialog.getByRole("textbox").fill("https://nas.local/sea.png");
  await dialog.getByRole("button", { name: "Use it" }).click();
  await expect(dialog.getByRole("alert")).toBeVisible();
  await expect.poll(backNow).toEqual({ color: "#102030" });

  await dialog.getByRole("radio", { name: "This PC" }).click();
  const buffer = await display.screenshot({ clip: { x: 0, y: 0, width: 400, height: 300 } });
  await dialog.getByLabel("File to add").setInputFiles({ name: "Sea.png", mimeType: "image/png", buffer });
  await expect(dialog.getByRole("radio", { name: "sea.webp" })).toBeChecked();
  // The arrows say what stays in view.
  await dialog.getByRole("button", { name: /^Its middle/ }).press("ArrowRight");
  await dialog.getByRole("button", { name: "Use it" }).click();
  await expect(dialog).toBeHidden();
  await expect.poll(backNow).toEqual({ color: "#102030", picture: "mine/sea.webp", middle: [55, 50] });
  await expect(own).toHaveCSS("background-image", /^url\("blob:/);
  await expect(own).toHaveCSS("background-position", "55% 50%");
  await display.context().close();
});
