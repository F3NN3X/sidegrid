import { createServer as createSite } from "node:http";
import { createServer } from "node:net";
import { expect, test } from "@playwright/test";
import { giveToken, listen, ownServer } from "./server.mjs";

let server;
let token;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  server = ownServer("obs");
  token = await server.start();
});

test.afterAll(() => server?.remove());

/** An address on this PC where nothing answers: never the owner's OBS. */
async function nowhere() {
  const listener = createServer();
  await new Promise((done) => listener.listen(0, "127.0.0.1", done));
  const { port } = listener.address();
  await new Promise((done) => listener.close(done));
  return `http://127.0.0.1:${port}`;
}

test("a connection is added, asks for its key again at another address, and goes", async ({ page }) => {
  // The address from before leads to the same page.
  await page.goto(server.studio("sources/connections"));
  await giveToken(page, token);
  await expect(page).toHaveURL(/#sources$/);
  const row = page.getByRole("listitem", { name: "OBS Studio" });
  await row.getByRole("button", { name: "OBS Studio" }).click();
  const form = page.getByRole("form", { name: "OBS Studio" });
  await form.getByLabel("Address").fill("obs.example");
  await form.getByLabel("Password").fill("typed-key-9041");
  await form.getByRole("button", { name: "Save" }).click();
  await expect(form.getByRole("alert")).toContainText("http://");
  await form.getByLabel("Address").fill(await nowhere());
  await form.getByRole("button", { name: "Test" }).click();
  await expect(form.getByRole("alert")).toContainText("Start OBS and enable its WebSocket server");
  await form.getByRole("button", { name: "Save" }).click();
  await expect(form).toBeHidden();
  // It isn't running on this PC, so there is nothing to do.
  await expect(row).toContainText("Start OBS and enable its WebSocket server");
  await expect(row).toContainText("Not running");
  const quiet = page.getByRole("list", { name: "No data" });
  await expect(quiet.getByRole("listitem", { name: "OBS Studio" })).toBeVisible();

  // Anywhere on its card, and with the keys. It is marked for as long as its form is there.
  await expect(row.getByRole("button")).toHaveCount(1);
  await row.click({ position: { x: 200, y: 6 } });
  await expect(form).toBeVisible();
  await expect(row).toHaveAttribute("aria-current", "true");
  await form.getByRole("button", { name: "Close" }).click();
  await expect(row).not.toHaveAttribute("aria-current");
  await row.getByRole("button", { name: "OBS Studio" }).press("Enter");
  await expect(form.getByLabel("Password")).toHaveValue("");
  await form.getByLabel("Address").fill(await nowhere());
  await form.getByRole("button", { name: "Save" }).click();
  await expect(row).toContainText("Enter the key again.");

  await row.getByRole("button", { name: "OBS Studio" }).click();
  // What was typed stays when it is turned off, and there is no way to write over what somebody else changed.
  await form.getByLabel("Microphone").fill("Desk mic");
  await form.getByRole("button", { name: "Turn off" }).click();
  await expect(form.getByRole("button", { name: "Turn on" })).toBeVisible();
  await expect(form.getByLabel("Microphone")).toHaveValue("Desk mic");
  const headers = { Authorization: `Bearer ${token}` };
  const elsewhere = { for: "obs", address: await nowhere() };
  const own = new URL("/api/connections/obs-studio", server.display()).href;
  expect((await page.request.put(own, { headers, data: elsewhere })).status()).toBe(204);
  await expect(form.getByRole("alert")).toContainText("Changed elsewhere");
  await form.getByRole("button", { name: "Save" }).click();
  await expect(form.getByRole("alert").first()).toContainText("Changed elsewhere");
  await expect(form).toBeVisible();

  await form.getByRole("button", { name: "Remove" }).click();
  await form.getByRole("button", { name: "Keep" }).click();
  await form.getByRole("button", { name: "Remove" }).click();
  await form.getByRole("button", { name: "Remove" }).click();
  await expect(row).toContainText("Add");
});

test("Enter searches for a place and saves nothing", async ({ page }) => {
  const saves = [];
  page.on("request", (request) => {
    if (request.method() === "POST" && request.url().endsWith("/api/connections")) saves.push(request.url());
  });
  // Never the internet.
  const places = [{ name: "Oslo", country: "Norway", latitude: 59.9, longitude: 10.7 }];
  await page.route("**/api/places?*", (route) => route.fulfill({ json: { places } }));
  await page.goto(server.studio("sources/connections"));
  await giveToken(page, token);
  await page.getByRole("button", { name: "Weather location" }).click();
  const form = page.getByRole("form", { name: "Weather location" });
  await form.getByLabel("Location").fill("Oslo");
  await form.getByLabel("Location").press("Enter");
  await expect(form.getByRole("button", { name: "Oslo, Norway" })).toBeVisible();
  await expect(form.getByRole("alert")).toBeHidden();
  expect(saves).toEqual([]);
});

test("an address that adds one opens its form, and the cards can be narrowed down", async ({ page }) => {
  await page.goto(server.studio("sources/connections/add/twitch"));
  await giveToken(page, token);
  await expect(page.getByRole("form", { name: "Twitch" })).toBeVisible();
  await expect(page).toHaveURL(/#sources$/);
  const card = page.getByRole("listitem", { name: "Twitch" });
  await expect(card).toHaveAttribute("aria-current", "true");
  const shown = page.getByRole("group", { name: "Filter" });
  await shown.getByRole("button", { name: /^Needs attention/ }).click();
  await expect(card).toBeHidden();
  // The form stays: it isn't left.
  await expect(page.getByRole("form", { name: "Twitch" })).toBeVisible();
  await shown.getByRole("button", { name: /^Not connected/ }).click();
  await expect(card).toBeVisible();
});

test("signing in shows where to go, and waits for it", async ({ page }) => {
  await page.goto(server.studio("sources/connections"));
  await giveToken(page, token);
  const row = page.getByRole("listitem", { name: "YouTube" });
  await row.getByRole("button", { name: "YouTube" }).click();
  const form = page.getByRole("form", { name: "YouTube" });
  await expect(form.getByRole("button", { name: "Save" })).toBeHidden();
  await form.getByRole("button", { name: "Sign in" }).click();
  await expect(form.getByRole("alert")).toBeVisible();
  await form.getByLabel("Client ID").fill("own-client");
  await form.getByLabel("Client secret").fill("typed-key-5127");
  await form.getByRole("button", { name: "Sign in" }).click();
  // The page is Google's, so nothing here opens it.
  const link = form.getByRole("link");
  await expect(link).toHaveAttribute("href", /^https:\/\/accounts\.google\.com\/.*client_id=own-client/);
  await expect(row).toContainText("Waiting for you to sign in.");
  await expect(form.getByLabel("Client secret")).toHaveValue("");
  await expect(form.getByRole("alert")).toBeHidden();

  // Closed and opened again, it still says where to go.
  const href = await link.getAttribute("href");
  await form.getByRole("button", { name: "Close" }).click();
  await row.getByRole("button", { name: "YouTube" }).click();
  await expect(link).toHaveAttribute("href", href);

  // What is typed while it waits is there when it is over.
  await form.getByLabel("Name").fill("Mine");

  const state = new URL(await link.getAttribute("href")).searchParams.get("state");
  const back = new URL("/sign-in/back", server.display());
  expect((await page.request.get(back.href)).status()).toBe(400);
  await expect(row).toContainText("Waiting for you to sign in.");
  // The user said no there: Google sends no code.
  back.search = new URLSearchParams({ state, error: "access_denied" }).toString();
  const said = await page.request.get(back.href);
  expect(said.status()).toBe(400);
  // Nothing of what came is in the address of what the browser shows.
  expect(said.url()).toBe(new URL("/sign-in/done", server.display()).href);
  await expect(row).toContainText("Google sign-in cancelled. Sign in again to connect.");
  await expect(link).toBeHidden();
  await expect(form.getByLabel("Name")).toHaveValue("Mine");
  await form.getByLabel("Name").fill("YouTube");

  // Again: what was typed is kept, though nobody is signed in.
  await form.getByRole("button", { name: "Sign in" }).click();
  await expect(link).toBeVisible();
});

test.describe(() => {
  let own;
  // It says to everything that it is Steam's own answer.
  const steam = createSite((_, answer) => answer.end("ns:x\nis_valid:true\n"));
  // Cargo builds the server with a stand-in in it, and that can take longer than a test may.
  test.beforeAll(async () => {
    test.setTimeout(600_000);
    await listen(steam);
    own = ownServer("obs", {}, `127.0.0.1:${steam.address().port}`);
  });
  test.afterAll(async () => {
    await own?.remove();
    steam.close();
  });

  test("what is typed while somebody signs in to Steam can be saved once they did", async ({ page }) => {
    const token = await own.start();
    await page.goto(own.studio("sources/connections/add/steam"));
    await giveToken(page, token);
    const form = page.getByRole("form", { name: "Steam" });
    await form.getByLabel("API key").fill("made-up-key");
    // Chosen again while it is on its way, it is the same form.
    let go;
    const isLetGo = new Promise((done) => {
      go = done;
    });
    await page.route("**/sign-in", async (route) => {
      await isLetGo;
      await route.continue();
    });
    await form.getByRole("button", { name: "Sign in" }).click();
    await expect(form.getByLabel("Name")).toBeDisabled();
    await page.evaluate(() => location.assign("#sources/connections/add/steam"));
    await page.getByRole("button", { name: "Leave without saving" }).click();
    await expect(page).toHaveURL(/#sources$/);
    go();
    const link = form.getByRole("link", { name: "Open the page" });
    const asked = new URL(await link.getAttribute("href")).searchParams;
    await form.getByLabel("Name").fill("Mine");

    const me = "https://steamcommunity.com/openid/id/76561197960287930";
    const back = new URL(asked.get("openid.return_to"));
    for (const [name, value] of Object.entries({
      ns: "http://specs.openid.net/auth/2.0",
      mode: "id_res",
      op_endpoint: "https://steamcommunity.com/openid/login",
      claimed_id: me,
      identity: me,
      return_to: back.href,
      response_nonce: "2026-01-01T00:00:00Zx",
      assoc_handle: "1",
      signed: "signed,op_endpoint,claimed_id,identity,return_to,response_nonce,assoc_handle",
      sig: "c2ln",
    }))
      back.searchParams.set(`openid.${name}`, value);
    expect((await page.request.get(back.href)).status()).toBe(200);
    await expect(link).toBeHidden();
    await expect(form.locator('[name="field:account"]')).toHaveValue("76561197960287930");
    await expect(form.getByLabel("Name")).toHaveValue("Mine");
    await expect(form.getByText("Changed elsewhere")).toBeHidden();
    await form.getByRole("button", { name: "Save" }).click();
    await expect(form).toBeHidden();
    await expect(page.getByRole("listitem", { name: "Mine" })).toBeVisible();
  });
});

test("a server's own certificate is only accepted by hand", async ({ page }) => {
  const shown = `sha256:${"0a".repeat(32)}`;
  const kind = { for: "acme.box/box", title: "Box", address: "yours", example: "https://box.example", fields: [] };
  await page.route("**/api/connection-kinds", (route) => route.fulfill({ json: { kinds: [kind] } }));
  const sent = [];
  await page.route("**/api/connection-try", (route) => {
    sent.push(route.request().postDataJSON().certificate);
    const is = sent.at(-1) === shown;
    return route.fulfill({ json: is ? { ok: true, say: "It works." } : { ok: false, say: "No.", certificate: shown } });
  });
  await page.route("**/api/connections", (route) => {
    if (route.request().method() !== "POST") return route.continue();
    sent.push(route.request().postDataJSON().certificate);
    return route.fulfill({ status: 201, json: { id: "box" } });
  });
  await page.goto(server.studio("sources/connections"));
  await giveToken(page, token);
  await page.getByRole("button", { name: "Box" }).click();
  const form = page.getByRole("form", { name: "Box" });
  await form.getByLabel("Address").fill("https://box.example");
  await form.getByRole("button", { name: "Test" }).click();
  await expect(form).toContainText("0A:0A:0A");
  await expect(form.getByRole("checkbox")).not.toBeChecked();
  await form.getByRole("checkbox").check();
  await form.getByRole("button", { name: "Test" }).click();
  await expect(form.getByRole("alert")).toContainText("It works.");
  await form.getByRole("button", { name: "Save" }).click();
  await expect(form).toBeHidden();
  expect(sent).toEqual([undefined, shown, shown]);
});
