// The server goes to another port while pages are open, and one of them has something that isn't saved, or no connection just then.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { freePort, giveToken, ownServer } from "./server.mjs";

const NOWHERE = "http://127.0.0.1:9";
let server;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  server = ownServer("clock,sensor-api");
  // Nobody is there: what runs on this PC isn't looked for.
  const network = { data: { address: NOWHERE } };
  writeFileSync(join(server.folder, "state/settings.json"), JSON.stringify({ format: 1, network }));
  await server.start();
});

test.afterAll(() => server?.remove());

const card = (id, at) => ({ id, widget: "sidegrid/value", at, title: id, settings: { value: "clock.day" } });
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 800, height: 480 },
  grid: { columns: 4, rows: 2 },
  theme: "sidegrid/classic",
  pages: [{ id: "one", title: "First", cards: [card("left", [0, 0, 2, 1]), card("right", [2, 0, 2, 1])] }],
};
const run = () => JSON.parse(readFileSync(join(server.folder, "state/run.json"), "utf8"));

/** Asks the server as the app does, wherever it is. */
async function ask(method, path, body, more = {}) {
  const { port, token } = run();
  const headers = { authorization: `Bearer ${token}`, "content-type": "application/json", ...more };
  const sent = { method, headers, body: body && JSON.stringify(body) };
  const answer = await fetch(`http://127.0.0.1:${port}/api/${path}`, sent);
  expect(answer.ok, `${method} ${path}: ${answer.status}`).toBe(true);
  return answer.json();
}
async function move() {
  const port = await freePort();
  await ask("POST", "network", { port, others: false });
  return port;
}
const isAt = (port) => (url) => Number(url.port) === port;
const asApp = (page) => page.addInitScript("window.__TAURI_INTERNALS__ = { invoke: async () => {} }");

test("a display that has no connection just then comes along, and one that shows its code asks for another", async ({
  page: display,
  context,
}) => {
  await ask("PUT", "files/screens/desk", screen, { "if-none-match": "*" });
  const code = (page) => page.getByRole("heading", { name: /^[A-Z]{6}$/ });
  const here = `http://127.0.0.1:${run().port}/`;
  await display.goto(here);
  await ask("POST", "displays/pair", { code: await code(display).textContent(), title: "Desk", screen: "mine/desk" });
  await expect(display.locator(".stage")).toBeVisible();
  const waits = await context.newPage();
  await waits.goto(here);
  const first = await code(waits).textContent();

  await display.route("**/api/live*", (route) => route.abort());
  await display.reload();
  await expect(display.getByText("Not connected.")).toBeVisible();
  const port = await move();
  await waits.waitForURL(isAt(port));
  await expect(code(waits)).not.toHaveText(first);
  expect(isAt(port)(new URL(display.url()))).toBe(false);
  await display.unroute("**/api/live*");
  await display.waitForURL(isAt(port));
  await expect(display.locator(".stage")).toBeVisible();
  await expect(display.getByText("Not connected.")).toBeHidden();
});

test("what a window didn't get saved goes along, and what is typed is asked about", async ({ context }) => {
  const [studio, settings] = [await context.newPage(), await context.newPage()];
  for (const page of [studio, settings]) await asApp(page);
  await ask("PUT", "files/screens/more", screen, { "if-none-match": "*" });
  // The studio has no live connection just then, and what it changes can't be saved.
  await studio.route("**/api/live*", (route) => route.abort());
  await studio.route("**/api/files/screens/**", (route) =>
    route.request().method() === "PUT" ? route.abort() : route.fallback(),
  );
  await studio.goto(`http://studio.localhost:${run().port}/studio/#edit/more/one`);
  await settings.goto(`http://studio.localhost:${run().port}/studio/?window=settings`);
  for (const page of [studio, settings]) await giveToken(page, run().token);
  const left = studio.locator('button[data-card="left"]');
  await expect(left).toBeVisible();
  await expect(settings.getByRole("navigation", { name: "Groups of settings" })).toBeVisible();

  // It is still there when the other window has gone, and its change came after that.
  const port = await move();
  await settings.waitForURL(isAt(port));
  await left.click();
  await studio.keyboard.press("Delete");
  await expect(left).toBeHidden();
  await studio.unroute("**/api/live*");
  await studio.waitForURL(isAt(port));
  await studio.unroute("**/api/files/screens/**");
  await giveToken(studio, run().token);
  // It was sent, and nobody knows whether it was saved: so it is asked.
  await studio.getByRole("button", { name: "Put it back" }).click();
  const cards = async () => (await ask("GET", "files/screens/more")).pages[0].cards.map(({ id }) => id);
  await expect.poll(cards).toEqual(["right"]);

  // Now something is typed: the page stays until that is saved, or gone.
  await studio.goto(`http://studio.localhost:${port}/studio/#sources/connections`);
  await giveToken(studio, run().token);
  await studio.getByRole("row", { name: "OBS Studio" }).getByRole("button", { name: "Add" }).click();
  const form = studio.getByRole("form", { name: "OBS Studio" });
  await form.getByLabel("Address").fill("obs.example");
  const next = await move();
  const question = studio.getByRole("dialog", { name: "Leave without saving?" });
  await expect(question).toContainText("Sidegrid is at another port now");
  await question.getByRole("button", { name: "Stay" }).click();
  await expect(form.getByLabel("Address")).toHaveValue("obs.example");
  expect(isAt(port)(new URL(studio.url()))).toBe(true);
  // The port before still takes it.
  await form.getByLabel("Address").fill(`http://127.0.0.1:${await freePort()}`);
  await form.getByRole("button", { name: "Save" }).click();
  await studio.waitForURL(isAt(next));
  const { connections } = await ask("GET", "connections");
  expect(connections).toHaveLength(1);
});

const TYPED = "127.0.0.1:10";
const question = (page, says) => page.getByRole("dialog", { name: "Leave without saving?" }).filter({ hasText: says });
const answer = (page, says, name) => question(page, says).getByRole("button", { name, exact: true }).click();
const MOVES = "for 10 seconds at most";
const OVER = "can't be saved here any more";

/** A studio with an address typed in, that nobody has saved. */
async function typing(context) {
  const page = await context.newPage();
  await asApp(page);
  // Not what runs on this PC.
  await page.route("**/api/sensor-programs", (route) => route.fulfill({ json: { programs: [] } }));
  await page.goto(`http://studio.localhost:${run().port}/studio/#sources/agents`);
  await giveToken(page, run().token);
  await page.getByRole("button", { name: "Overview" }).click();
  await page.getByRole("button", { name: "Change where the sensors come from" }).click();
  const form = page.getByRole("form", { name: "Sensors of this PC" });
  await form.getByLabel("Address").fill(TYPED);
  return { page, form };
}
const isThere = async () => (await ask("GET", "files/settings")).network?.data?.address;

test("the user hears that the time to save is over, and nothing that is typed goes without a word", async ({
  context,
}) => {
  const { page, form } = await typing(context);
  const port = run().port;
  const next = await move();
  await answer(page, MOVES, "Stay");
  await answer(page, OVER, "Stay");
  await form.getByRole("button", { name: "Save" }).click();
  await expect(form.getByRole("alert")).toContainText("Not saved: the server doesn't answer.");
  await expect(form.getByLabel("Address")).toHaveValue(TYPED);
  expect(isAt(port)(new URL(page.url()))).toBe(true);
  expect(await isThere()).toBe(NOWHERE);
  await form.getByRole("button", { name: "Close" }).click();
  await answer(page, "What you typed isn't saved.", "Leave");
  await page.waitForURL(isAt(next));

  // In time it is saved, and the form closes only then.
  const again = await typing(context);
  const last = await move();
  await answer(again.page, MOVES, "Stay");
  await again.form.getByRole("button", { name: "Save" }).click();
  await again.page.waitForURL(isAt(last));
  expect(await isThere()).toBe(`http://${TYPED}`);
});

test("a question about the move that another one took the place of is asked again, and the window goes", async ({
  context,
}) => {
  const { page, form } = await typing(context);
  await form.getByLabel("Address").fill("127.0.0.1:11");
  const next = await move();
  await expect(question(page, MOVES)).toBeVisible();
  await page.goBack();
  await answer(page, "What you typed isn't saved.", "Stay");
  await expect(question(page, "Sidegrid is at another port now")).toBeVisible();
  await expect(form.getByLabel("Address")).toHaveValue("127.0.0.1:11");
  await page.goBack();
  await answer(page, "What you typed isn't saved.", "Leave");
  await page.waitForURL(isAt(next));
});
