import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { expect, test } from "@playwright/test";
import { programOf } from "../../tools/programs.mjs";
import { giveToken, ownServer } from "./server.mjs";

let server;
let token;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  programOf("examples/started");
  server = ownServer("clock");
  token = await server.start();
});
test.afterAll(() => server?.remove());

const screen = {
  format: 1,
  title: "Desk",
  size: { width: 800, height: 480 },
  grid: { columns: 4, rows: 2 },
  theme: "sidegrid/classic",
  pages: [{ id: "one", title: "First", cards: [{ id: "key", widget: "sidegrid/clock", at: [0, 0, 4, 2] }] }],
};

// Good test, it found this: a new switch had no control in Settings.
test("a program is allowed at a key, pressed on a display, and seen in the log", async ({ page: display, context }) => {
  const ask = async (method, path, body, more = {}) => {
    const headers = { authorization: `Bearer ${token}`, "content-type": "application/json", ...more };
    const answer = await fetch(server.display() + path, { method, headers, body: JSON.stringify(body) });
    expect(answer.ok, `${method} ${path}: ${answer.status}`).toBe(true);
  };
  await ask("PUT", "api/files/screens/desk", screen, { "if-none-match": "*" });
  await display.goto(server.display());
  const code = await display.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  await ask("POST", "api/displays/pair", { code, title: "Desk", screen: "mine/desk" });
  const key = display.locator(".stage");
  await expect(key).toBeVisible();

  const studio = await context.newPage();
  await studio.goto(server.studio("edit/desk/one"));
  await giveToken(studio, token);
  await studio.locator("[data-card]").first().click();
  const details = studio.getByRole("complementary", { name: "Details" });
  await details.locator("summary", { hasText: "Tap, hold and swipe" }).click();
  await details.getByRole("button", { name: "Choose action" }).first().click();
  await studio.getByRole("menuitem", { name: "Start a program" }).click();
  const dialog = studio.getByRole("dialog");
  await dialog.getByRole("button", { name: "Browse…" }).click();
  // As Windows copies it.
  const run = resolve("target/debug/examples/started.exe");
  const out = join(server.folder, "it & 100% ran.txt");
  await dialog.getByLabel("Program file").fill(`"${run}"`);
  await dialog.getByLabel("Name", { exact: true }).fill("Mine");
  await dialog.getByLabel("Arguments").fill(`${out}\nsaid "so"`);
  await dialog.getByRole("button", { name: "Continue" }).click();
  const whole = dialog.getByRole("region", { name: "Command" });
  await expect(whole).toContainText(run);
  await expect(whole.getByRole("listitem")).toHaveText([out, 'said "so"']);
  await dialog.getByRole("button", { name: "Allow program" }).click();
  await expect(dialog).toBeHidden();

  // It is allowed, and the switch for all of them is still off.
  const text = () =>
    display
      .locator("body")
      .evaluate((body) => body.textContent + (body.querySelector(".host")?.shadowRoot?.textContent ?? ""));
  /** Undefined: the display hasn't got the key as it is now yet. */
  const press = async () => {
    const answer = display.waitForResponse((one) => one.url().endsWith("/api/do"), { timeout: 2000 });
    const [went] = await Promise.all([answer.catch(() => undefined), key.click()]);
    return went?.status();
  };
  await expect.poll(press).toBe(502);
  await expect.poll(text).toContain("Program launches disabled");
  expect(existsSync(out)).toBe(false);
  await details.getByRole("button", { name: "Enable launches" }).click();
  await expect.poll(press).toBe(202);
  await expect.poll(() => existsSync(out)).toBe(true);
  expect(readFileSync(out, "utf8")).toBe('said "so"');

  const settings = await context.newPage();
  await settings.goto(server.studio("safety").replace("/studio/", "/studio/?window=settings"));
  await giveToken(settings, token);
  const log = settings.getByRole("region", { name: "Program launch history" });
  await expect(log.getByRole("row").first()).toContainText(/Mine.*Started.*Desk/);
  await settings.getByRole("button", { name: "Remove Mine" }).click();
  await expect(settings.getByText("disables its buttons on Desk, page First.")).toBeVisible();
  await settings.getByRole("button", { name: "Remove", exact: true }).click();
  await expect.poll(press).toBe(502);
  await expect(log.getByRole("row").first()).toContainText("not allowed");
});
