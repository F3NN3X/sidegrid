import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { giveToken, ownServer, SAVED } from "./server.mjs";

let server;

test.beforeAll(() => {
  test.setTimeout(600_000);
  server = ownServer("clock");
});
test.afterAll(() => server?.remove());

/** Everything of a widget that sends something on a display. */
const pad = {
  format: 1,
  title: "Pad",
  icon: "cpu",
  view: {
    row: [
      { button: "Tap", tap: { do: "timer.start", with: { minutes: 5 } } },
      { button: "Hold", tap: { do: "timer.stop" }, hold: { do: "timer.pause" } },
      { button: "More", tap: { keys: [{ title: "Stop", tap: { do: "timer.stop" } }] } },
      { button: "Deck", tap: { do: "deck.press", with: { deck: "one", key: "4" } } },
      { button: "Other", tap: { screen: "sidegrid/starter" } },
      { fader: "clock.week", min: 0, max: 100, do: "audio.level", with: { channel: "main" }, grow: 1 },
    ],
  },
};
const focus = { do: "timer.focus", with: { focus: 9, break: 1 } };
/** A script can only send what the file of its widget has. */
const written = {
  format: 1,
  title: "Written",
  icon: "cpu",
  script: "view.js",
  reads: ["clock.day"],
  settings: [{ type: "action", id: "go", title: "Go", default: focus }],
};
const SCRIPT = `export const view = () => ({ button: "Script", tap: ${JSON.stringify(focus)} });`;
const card = (id, widget, at) => ({ id, widget, at });
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 1200, height: 400 },
  grid: { columns: 12, rows: 4 },
  theme: "sidegrid/classic",
  pages: [
    {
      id: "one",
      title: "First",
      cards: [
        card("pad", "mine/pad", [0, 0, 12, 2]),
        card("written", "mine/written", [0, 2, 4, 2]),
        card("clock", "sidegrid/clock", [4, 2, 4, 2]),
        card("week", "sidegrid/value", [8, 2, 4, 2]),
      ],
    },
    { id: "two", title: "Second", cards: [] },
  ],
  rules: [{ id: "late", when: { value: "clock.week", above: 101 }, page: "two" }],
  pinned: [{ id: "rail", edge: "left", size: 64, rail: [{ pages: true }] }],
};

test("Preview sends nothing whatever is touched, and a copy for another size is on a display", async ({
  page: studio,
  context,
}) => {
  const folder = join(server.folder, "mine/widgets/written");
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, "widget.json"), JSON.stringify(written));
  writeFileSync(join(folder, "view.js"), SCRIPT);
  // Left out, it is as this Windows has it.
  const settings = { format: 1, units: { clock: "24" } };
  writeFileSync(join(server.folder, "state/settings.json"), JSON.stringify(settings));
  const token = await server.start();
  const api = (method, path, more = {}) =>
    context.request.fetch(new URL(path, server.display()).href, {
      ...more,
      method,
      headers: { Authorization: `Bearer ${token}`, ...more.headers },
    });
  for (const [path, data] of [
    ["widgets/pad", pad],
    ["screens/desk", screen],
  ]) {
    const made = await api("PUT", `/api/files/${path}`, { data, headers: { "If-None-Match": "*" } });
    expect(made.status(), await made.text()).toBe(201);
  }
  const display = await context.newPage();
  await display.goto(server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  const letIn = await api("POST", "/api/displays/pair", { data: { code, title: "Tablet", screen: "mine/desk" } });
  expect(letIn.ok(), await letIn.text()).toBe(true);

  await studio.goto(server.studio("edit/desk/one"));
  await giveToken(studio, token);
  await expect(studio.getByRole("banner").getByText("Saved, live")).toBeVisible();
  /** All that the page sends and doesn't only ask for. Which values it wants to hear of is no message to anybody. */
  const sent = [];
  studio.on("request", (request) => {
    const { pathname } = new URL(request.url());
    if (request.method() !== "GET" && !pathname.startsWith("/api/live/")) sent.push(`${request.method()} ${pathname}`);
  });
  studio.on("websocket", (socket) => sent.push(socket.url()));

  await studio.getByRole("button", { name: "Preview", exact: true }).click();
  const preview = studio.getByRole("dialog", { name: "Preview" });
  await expect(preview.getByText(/Nothing is sent$/)).toBeVisible();
  const said = preview.getByRole("status", { name: "What it would do" });
  const key = (name) => preview.getByRole("button", { name, exact: true });
  await key("Tap").click();
  await expect(said).toHaveText("On a display: Start a timer (minutes 5). Nothing was sent.");
  await key("Hold").click({ delay: 700 });
  await expect(said).toContainText("Pause or go on");
  await key("Script").click();
  await expect(said).toContainText("Start focus rounds");
  await key("Deck").click();
  await expect(said).toContainText("deck one, key 4");
  await key("Other").click();
  await expect(said).toContainText("open the screen");
  await key("More").click();
  await key("Stop").click();
  await expect(said).toContainText("Stop the timer");
  await expect(key("Stop")).toBeHidden();
  const fader = await preview.locator(".fader").boundingBox();
  await studio.mouse.move(fader.x + fader.width / 2, fader.y + fader.height / 2);
  await studio.mouse.down();
  await studio.mouse.move(fader.x + fader.width / 2, fader.y + fader.height * 0.2, { steps: 6 });
  await studio.mouse.up();
  await expect(said).toContainText("Set a volume");

  // What is open on the page goes first, and then a swipe turns the page.
  await key("More").click();
  await expect(key("Stop")).toBeVisible();
  await studio.keyboard.press("Escape");
  await expect(key("Stop")).toBeHidden();
  const { x, y, width, height } = await preview.locator(".host").boundingBox();
  await studio.mouse.move(x + width * 0.9, y + height * 0.75);
  await studio.mouse.down();
  await studio.mouse.move(x + width * 0.5, y + height * 0.75, { steps: 6 });
  await studio.mouse.up();
  await expect(preview.locator('.stage[data-page="two"]')).toBeVisible();
  await key("First").click();
  await expect(preview.locator('.stage[data-page="one"]')).toBeVisible();
  // They are only loaded now, and the screen is drawn anew when they come: a press that is held just then would be lost.
  await preview.getByLabel("Values to try it with").selectOption({ label: "Very long names" });
  await expect(preview.getByText("21:48:07")).toBeVisible();
  await studio.keyboard.press("Escape");
  await expect(preview).toBeHidden();
  // Back where it was, and the values are still those: it says so.
  await expect(studio).toHaveURL(/#edit\/desk\/one$/);
  await expect(studio.getByText("made up, only in this window")).toBeVisible();
  expect(sent).toEqual([]);
  await expect(display.locator('.stage[data-page="one"]')).toBeVisible();
  await expect(display.getByText("21:48:07")).toBeHidden();
  await studio.getByRole("button", { name: "Values of now" }).click();

  await studio.getByRole("button", { name: "Look at it in another size" }).click();
  await studio.getByRole("menuitemradio", { name: /^Upright/ }).click();
  await studio.getByRole("button", { name: "Arrange for this size…" }).click();
  expect(sent).toEqual([]);
  const question = studio.getByRole("dialog", { name: "Arrange for 1080 × 1920" });
  await question.getByLabel("Show it on").selectOption({ label: "Tablet" });
  await question.getByRole("button", { name: "Make the copy" }).click();
  await expect(studio).toHaveURL(/#edit\/desk-upright/);
  await expect(display.locator(".card:not([data-pinned])")).toHaveCount(4);
  const saved = async (id) => (await api("GET", `/api/files/screens/${id}`)).json();
  expect(await saved("desk")).toEqual({ ...screen, ...SAVED });
  const copy = await saved("desk-upright");
  expect(copy.size).toEqual({ width: 1080, height: 1920 });
  expect(copy.rules).toEqual(screen.rules);
  expect(copy.pages[0].cards.map(({ id }) => id)).toEqual(["pad", "written", "clock", "week"]);
  const { displays } = await (await api("GET", "/api/displays")).json();
  expect(displays[0].screen).toBe("mine/desk-upright");
});
