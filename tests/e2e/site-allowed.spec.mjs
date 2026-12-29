import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { madeUpPc } from "./made-up.mjs";
import { giveToken } from "./server.mjs";

let pc;
test.beforeAll(async () => {
  test.setTimeout(600_000);
  pc = await madeUpPc();
  await pc.start();
});
test.afterAll(() => pc?.remove());

const SITE = "https://chat.example.com";
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 800, height: 480 },
  grid: { columns: 2, rows: 1 },
  theme: "sidegrid/classic",
  pages: [
    {
      id: "one",
      title: "First",
      cards: [{ id: "chat", widget: "sidegrid/web-page", at: [0, 0, 2, 1], settings: { url: `${SITE}/rooms` } }],
    },
  ],
};
const kept = (file) => JSON.parse(readFileSync(join(pc.server.folder, file), "utf8"));
const allowed = () => kept("state/settings.json").safety?.sites;
const isKept = () => kept("mine/screens/desk/screen.json").pages[0].cards[0].settings.keep;
const token = () => kept("state/run.json").token;

/** A page as in a window of the app, which notes what it is asked. `no`: what it answers to this command. */
async function asApp(page, no = {}) {
  await page.addInitScript((no) => {
    window.asked = [];
    window.__TAURI_INTERNALS__ = {
      invoke: async (command, given) => {
        if (/^sites?_(?!whole)/.test(command))
          window.asked.push([command, given?.address ?? "", ...(given?.client ? [given.client] : [])]);
        if (no[command]) throw no[command];
        if (command === "site_whole") return "example.com";
      },
    };
  }, no);
}
/** What the server would hear from the site: nothing here goes to the internet. */
const refuses = (page) => page.route("**/api/web-page?*", (route) => route.fulfill({ json: { refuses: true } }));
const asked = (page) => page.evaluate(() => window.asked);

test("a site keeps its user signed in only once they said yes to that site, and Settings takes that back", async ({
  page,
  context,
}) => {
  await pc.ask("PUT", "api/files/screens/desk", screen, { "if-none-match": "*" });
  await asApp(page);
  await refuses(page);
  await page.goto(pc.server.studio("edit/desk/one"));
  await giveToken(page, token());
  await page.locator('button[data-card="chat"]').click();
  const on = page.getByRole("switch", { name: "Show in Sidegrid's own browser" });
  const question = page.getByRole("dialog", { name: "Show in Sidegrid's own browser?" });
  const refused = page.getByText("This site refuses to be shown in a card.");
  await expect(refused).toBeVisible();
  await page.getByRole("button", { name: "Turn on…" }).click();
  await expect(question).toContainText(SITE);
  await expect(question).toContainText("This allows all of example.com");
  await question.getByRole("button", { name: "Cancel" }).click();
  await expect(on).not.toBeChecked();
  await on.click();
  await question.getByRole("button", { name: "Allow" }).click();
  await expect(on).toBeChecked();
  await expect.poll(allowed).toEqual([SITE]);
  await expect.poll(isKept).toBe(true);
  await expect(refused).toBeHidden();
  await page.getByRole("combobox", { name: "When not shown" }).selectOption("Keep running");
  await expect.poll(() => kept("mine/screens/desk/screen.json").pages[0].cards[0].settings.runs).toBe(true);
  await page.getByRole("combobox", { name: "Site sees" }).selectOption("Your own text");
  const name = page.getByRole("textbox", { name: "Browser name" });
  await name.fill("é");
  await expect(page.getByText("without accents")).toBeVisible();
  await name.fill("Other/1");
  await expect.poll(() => kept("mine/screens/desk/screen.json").pages[0].cards[0].settings.agent).toBe("Other/1");
  await page.getByRole("button", { name: "Sign in…" }).click();
  await expect.poll(() => asked(page)).toEqual([["site_sign_in", `${SITE}/rooms`, { agent: "Other/1" }]]);

  const settings = await context.newPage();
  await asApp(settings, { sites_clear: "Not everything could be deleted. Restart Sidegrid and try again." });
  await settings.goto(pc.server.studio("safety").replace("/studio/", "/studio/?window=settings"));
  await giveToken(settings, token());
  const row = settings.getByRole("group", { name: "Signed-in web pages" });
  await expect(row).toContainText(SITE);
  await row.getByRole("button", { name: "Sign out and clear" }).click();
  // Nothing goes before the question is answered.
  expect(await asked(settings)).toEqual([]);
  await settings.getByRole("button", { name: "Sign out and clear" }).last().click();
  await expect(row.getByRole("alert")).toContainText("Not everything could be deleted.");
  expect(await asked(settings)).toEqual([["sites_clear", ""]]);
  expect(allowed()).toEqual([SITE]);
  await row.getByRole("button", { name: `Remove ${SITE}` }).click();
  await settings.getByRole("button", { name: "Remove", exact: true }).click();
  await expect.poll(allowed).toBeUndefined();

  // The card still wants it, and says what is missing.
  await expect(page.getByText(`${SITE} isn't allowed in Sidegrid's own browser on this PC.`)).toBeVisible();
  await expect(page.getByRole("button", { name: "Sign in…" })).toBeHidden();
});

test("in a browser nobody says yes", async ({ page }) => {
  await pc.ask("PUT", "api/files/screens/other", screen, { "if-none-match": "*" });
  await refuses(page);
  await page.goto(pc.server.studio("edit/other/one"));
  await giveToken(page, token());
  await page.locator('button[data-card="chat"]').click();
  await expect(page.getByRole("switch", { name: "Show in Sidegrid's own browser" })).toBeDisabled();
  await expect(page.getByText("Turn this on in the Sidegrid app on this PC.")).toBeVisible();
});
