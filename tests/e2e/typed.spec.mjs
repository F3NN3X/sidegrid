import { resolve } from "node:path";
import { expect, test } from "@playwright/test";
import { build } from "vite";
import { giveToken, ownServer } from "./server.mjs";

let server;
let token;
/** The page with two cards, as one script. */
let script;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  server = ownServer("obs");
  token = await server.start();
  const input = resolve("tests/e2e/typed.page.tsx");
  const { output } = await build({
    configFile: false,
    logLevel: "warn",
    build: { write: false, rolldownOptions: { input } },
  });
  script = output.find((file) => file.type === "chunk").code;
});

test.afterAll(() => server?.remove());

for (const how of ["plain", "keyed"]) {
  test(`a number goes to the card it was typed for (${how})`, async ({ page }) => {
    await page.route("**/typed.html", (route) =>
      route.fulfill({
        contentType: "text/html",
        body: '<div id="app"></div><script type="module" src="typed.js"></script>',
      }),
    );
    await page.route("**/typed.js", (route) => route.fulfill({ contentType: "text/javascript", body: script }));
    await page.goto(`/typed.html#${how}`);
    await page.getByLabel("Size").fill("70");
    await page.getByRole("button", { name: "Card b" }).click();
    await expect(page.getByRole("status")).toHaveText('{"a":50,"b":2}');
    await expect(page.getByLabel("Size")).toHaveValue("2");
  });
}

test("what is typed for a connection goes only when the user says so", async ({ page }) => {
  await page.goto(server.studio("sources/agents"));
  await giveToken(page, token);
  await page.getByRole("button", { name: "Sources", exact: true }).click();
  await page.getByRole("button", { name: "OBS Studio" }).click();
  const form = page.getByRole("form", { name: "OBS Studio" });
  const question = page.getByRole("dialog", { name: "Leave without saving?" });
  const stays = async () => {
    await question.getByRole("button", { name: "Stay" }).click();
    await expect(question).toBeHidden();
    await expect(page).toHaveURL(/#sources$/);
    await expect(form.getByLabel("Password")).toHaveValue("typed-key-3308");
  };

  await form.getByLabel("Password").fill("typed-key-3308");
  await page.getByRole("button", { name: "Steam" }).click();
  await stays();
  await page.getByRole("button", { name: "All values" }).click();
  await stays();
  await page.getByRole("button", { name: "Marketplace" }).click();
  await stays();
  // The browser is there already when the studio hears of it.
  await page.evaluate(() => history.back());
  await stays();
  await page.evaluate(() => history.back());
  await question.getByRole("button", { name: "Leave without saving" }).click();
  await expect(page).toHaveURL(/#sources\/agents$/);
  await expect(page.getByRole("heading", { name: "Coding agents" })).toBeVisible();

  // Nothing of it is left, and where nothing is typed nothing is asked.
  await page.getByRole("button", { name: "Sources", exact: true }).click();
  await page.getByRole("button", { name: "OBS Studio" }).click();
  await expect(form.getByLabel("Password")).toHaveValue("");
  // Where one is already isn't leaving, and after a yes the focus is where it began.
  await form.getByLabel("Password").fill("typed-key-3308");
  await page.getByRole("button", { name: "Sources", exact: true }).click();
  await expect(question).toBeHidden();
  await page.getByRole("button", { name: "Close" }).click();
  await question.getByRole("button", { name: "Leave without saving" }).click();
  await expect(form).toBeHidden();
  await expect(page.getByRole("button", { name: "OBS Studio" })).toBeFocused();
  await page.getByRole("button", { name: "OBS Studio" }).click();
  await page.getByRole("button", { name: "Marketplace" }).click();
  await expect(page.getByRole("heading", { name: "Marketplace" })).toBeVisible();
});
