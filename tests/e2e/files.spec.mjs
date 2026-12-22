import { expect, test } from "@playwright/test";
import { build } from "vite";
import { giveToken, ownServer } from "./server.mjs";

let server;
let script;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  server = ownServer("clock");
  const lib = { entry: `${import.meta.dirname}/files-page.tsx`, formats: ["iife"], name: "page" };
  const made = await build({
    configFile: false,
    logLevel: "error",
    define: { "process.env.NODE_ENV": '"production"' },
    build: { lib, write: false },
  });
  script = made[0].output[0].code;
});

test.afterAll(() => server?.remove());

const card = { id: "day", widget: "sidegrid/value", at: [0, 0, 1, 1], settings: { value: "clock.day" } };
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 800, height: 480 },
  grid: { columns: 4, rows: 2 },
  theme: "sidegrid/classic",
  pages: [
    { id: "one", title: "First", cards: [card] },
    { id: "two", title: "Second", cards: [] },
  ],
};

test("nothing is lost with two studios, a mistake, a server that goes away and a window that closes", async ({
  browser,
}) => {
  // One browser with several windows: they share what it keeps.
  const context = await browser.newContext({ bypassCSP: true });
  let token = await server.start();
  const api = (method, path, more = {}) =>
    context.request.fetch(new URL(path, server.display()).href, {
      ...more,
      method,
      headers: { Authorization: `Bearer ${token}`, ...more.headers },
    });
  const made = await api("PUT", "/api/files/screens/desk", { data: screen, headers: { "If-None-Match": "*" } });
  expect(made.status(), await made.text()).toBe(201);
  const titles = async () => {
    const { pages } = await (await api("GET", "/api/files/screens/desk")).json();
    return pages.map(({ title }) => title).join(", ");
  };

  const opened = async () => {
    const page = await context.newPage();
    await page.goto(server.studio());
    await page.addScriptTag({ content: script });
    await giveToken(page, token);
    const shown = page.locator("output[data-is]");
    await expect(shown).toHaveAttribute("data-is", /^(saved|late)$/);
    return { page, shown };
  };
  const rename = ({ page }, id, title) =>
    page.evaluate(
      ([id, title]) =>
        window.desk.change((doc) => ({
          ...doc,
          pages: doc.pages.map((page) => (page.id === id ? { ...page, title } : page)),
        })),
      [id, title],
    );
  // On a busy PC the displays can be late. It is saved all the same.
  const hasSaved = ({ shown }) => expect(shown).toHaveAttribute("data-is", /^(saved|late)$/);
  /** As the server's event will. */
  const tell = async ({ page }) => {
    const version = (await api("GET", "/api/files/screens/desk")).headers().etag.replaceAll('"', "");
    await page.evaluate((version) => window.files.told("screens", "desk", version), version);
  };

  const [a, b] = [await opened(), await opened()];
  await rename(a, "one", "A");
  await hasSaved(a);
  // This one doesn't know of it, so its save is refused as stale first.
  await rename(b, "two", "B");
  await expect(b.shown).toHaveText("A, B");
  await hasSaved(b);
  expect(await titles()).toBe("A, B");

  // Undo leaves what the other one changed since.
  await rename(b, "one", "B");
  await hasSaved(b);
  await tell(a);
  await expect(a.shown).toHaveText("B, B");
  await a.page.evaluate(() => window.desk.undo());
  await expect(a.shown).toHaveAttribute("data-said", "left");
  await hasSaved(a);
  expect(await titles()).toBe("B, B");

  // Refused, it is kept, and saved with what the other one did meanwhile once it is right.
  const setWidget = (widget) =>
    a.page.evaluate(
      (widget) =>
        window.desk.change((doc) => {
          const [one, ...others] = doc.pages;
          return { ...doc, pages: [{ ...one, cards: one.cards.map((card) => ({ ...card, widget })) }, ...others] };
        }),
      widget,
    );
  await setWidget("sidegrid/none");
  await expect(a.shown).toHaveAttribute("data-is", "refused");
  await expect(a.shown).toHaveAttribute("data-found", /pages\[0\]\.cards\[0\]/);
  await rename(b, "two", "Meanwhile");
  await hasSaved(b);
  await setWidget("sidegrid/value");
  await hasSaved(a);
  await rename(a, "one", "Right");
  await hasSaved(a);
  await tell(b);
  await expect(b.shown).toHaveText("Right, Meanwhile");

  // Both go on without the server, and one of them is closed before it is back.
  await server.kill();
  await rename(a, "one", "Closed");
  await rename(b, "two", "Open");
  for (const { shown } of [a, b]) await expect(shown).toHaveAttribute("data-is", "gone");
  await expect(a.shown).toHaveText("Closed, Meanwhile");
  await a.page.close();
  token = await server.start();
  // Its save was sent and never answered, so the next window asks before it is put on.
  const c = await opened();
  await expect(c.shown).toHaveText("Right, Meanwhile");
  await expect(c.shown).toHaveAttribute("data-said", "old");
  await c.page.evaluate(() => window.desk.takeOld());
  await expect(c.shown).toHaveText("Closed, Meanwhile");
  await hasSaved(c);
  expect(await titles()).toBe("Closed, Meanwhile");
  await giveToken(b.page, token);
  await expect(b.shown).toHaveText("Closed, Open");
  await hasSaved(b);
  expect(await titles()).toBe("Closed, Open");
  // Nothing of it is left. What the frame keeps there, such as light or dark, is no work.
  const kept = await c.page.evaluate(() => Object.keys(localStorage));
  expect(kept.filter((key) => !key.startsWith("studio."))).toEqual([]);
  // What was left there is one step here.
  await c.page.evaluate(() => window.desk.undo());
  await expect(c.shown).toHaveText("Right, Open");
  await hasSaved(c);
  await context.close();
});
