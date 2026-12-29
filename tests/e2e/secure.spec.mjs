// https at home, as a display meets it. Everything is on this PC, and no certificate is installed: a browser that has it is made up by one
// that takes any.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { giveToken, ownServer } from "./server.mjs";

const NAME = "kiosk.test";
// Only an address that isn't this PC's own is as one of another device.
test.use({
  launchOptions: {
    args: [`--host-resolver-rules=MAP ${NAME} 127.0.0.1, MAP desk 127.0.0.1, MAP desk.local 127.0.0.1`],
  },
});

let server;
let token;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  server = ownServer("clock", { SIDEGRID_HTTPS_HERE: "1" });
  writeFileSync(
    join(server.folder, "state/settings.json"),
    JSON.stringify({ format: 1, network: { names: [NAME, "desk", "desk.local"], pages: ["http://nas.test:8080"] } }),
  );
  token = await server.start();
});
test.afterAll(() => server?.remove());

const there = () => server.display().replace("127.0.0.1", NAME);
const ask = async (method, path, body, more = {}) => {
  const headers = { authorization: `Bearer ${token}`, "content-type": "application/json", ...more };
  const answer = await fetch(`${server.display()}api/${path}`, { method, headers, body: body && JSON.stringify(body) });
  expect(answer.ok, `${method} ${path}: ${answer.status}`).toBe(true);
  return answer.status === 204 ? undefined : answer.json();
};
const card = { id: "nas", widget: "sidegrid/web-page", at: [0, 0, 4, 2], settings: { url: "http://nas.test:8080/" } };
const screen = {
  ...{ format: 1, title: "Desk", size: { width: 800, height: 480 }, grid: { columns: 4, rows: 2 } },
  theme: "sidegrid/classic",
  pages: [{ id: "one", title: "First", cards: [card] }],
};

test("a display goes to https by itself, with its key, once its browser trusts the certificate", async ({
  browser,
}) => {
  await ask("PUT", "files/screens/desk", screen, { "if-none-match": "*" });
  const old = await (await browser.newContext()).newPage();
  await old.goto(there());
  const code = await old.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  await ask("POST", "displays/pair", { code, title: "Desk", screen: "mine/desk" });
  await expect(old.locator(".stage")).toBeVisible();
  const address = old.url();
  const { works, certificate } = await ask("PUT", "secure", { on: true });
  expect(works).toBe(true);
  expect(certificate.names).toContain(NAME);

  // One without the certificate asks, and stays where it is.
  const asked = old.waitForEvent("requestfailed", (request) => request.url().startsWith("https:"));
  await old.reload();
  await asked;
  await expect(old.locator(".stage")).toBeVisible();
  expect(old.url()).toBe(address);
  await old.goto(`${there()}certificate`);
  await expect(old.getByRole("link", { name: "Get the certificate" })).toBeVisible();
  // What it could show of the fingerprint proves nothing.
  expect(await old.locator("main").textContent()).not.toContain(certificate.fingerprint.slice(0, 4).toUpperCase());

  const page = await (await browser.newContext({ ignoreHTTPSErrors: true })).newPage();
  await page.goto(address);
  await page.waitForURL(address.replace("http:", "https:"));
  await expect(page.getByText("This page has no https")).toBeVisible();
  await expect.poll(async () => (await ask("GET", "displays")).displays[0].secure).toBe(true);
  // The certificate isn't good for a word alone, and a page that was opened by one finds the way.
  const bare = address.replace(NAME, "desk");
  expect(certificate.names).not.toContain("desk");
  await page.goto(bare);
  await page.waitForURL(bare.replace("http:", "https:").replace("desk", "desk.local"));
  await expect(page.locator(".stage")).toBeVisible();
  await page.goto(`${there()}certificate`);
  await expect(page.getByText("This device trusts the certificate")).toBeVisible();
});

test("the settings give the certificate, and take it away", async ({ page }) => {
  await ask("DELETE", "secure");
  // Others may not really connect in a test.
  await page.route("**/api/network", async (route) => {
    await route.fulfill({ json: { ...(await ask("GET", "network")), others: true, pc: "KIOSK" } });
  });
  await page.goto(server.studio("network").replace("/studio/", "/studio/?window=settings"));
  await giveToken(page, token);
  const row = page.getByRole("group", { name: "Secure connection (https)" });
  await row.getByRole("switch").click();
  const saved = page.waitForEvent("download");
  await row.getByRole("button", { name: "Save certificate file" }).click();
  const file = readFileSync(await (await saved).path());
  const { certificate } = await ask("GET", "secure");
  expect(createHash("sha256").update(file).digest("hex")).toBe(certificate.fingerprint);
  const shown = certificate.fingerprint.slice(0, 16).toUpperCase().match(/../g).join(":");
  await expect(row.getByText(shown, { exact: true })).toBeVisible();
  // Of the names this PC was given one can't be in it, and it is said why.
  await expect(row.getByRole("listitem")).toHaveText([/^desk: a certificate for one word /]);
  await row.getByRole("button", { name: "Remove certificate…" }).click();
  await row.getByRole("button", { name: "Remove certificate", exact: true }).click();
  await expect(row.getByRole("switch")).not.toBeChecked();
  expect((await ask("GET", "secure")).certificate).toBeUndefined();
});
