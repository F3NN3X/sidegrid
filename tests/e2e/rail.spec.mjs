import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";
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
    { id: "one", title: "First", cards: [] },
    { id: "two", title: "Second", cards: [] },
  ],
  pinned: [
    {
      id: "rail",
      edge: "left",
      size: 80,
      rail: [{ pages: true }, { id: "lock", title: "Lock", icon: "lock", tap: { do: "screen.lock" } }],
    },
  ],
};

test("the rail opens from the page at the key that is pressed, and is still pulled as a whole", async ({
  page,
  context,
}) => {
  const token = await server.start();
  const file = new URL("/api/files/screens/desk", server.display()).href;
  const headers = { Authorization: `Bearer ${token}` };
  const made = await context.request.put(file, { data: screen, headers: { ...headers, "If-None-Match": "*" } });
  expect(made.status(), await made.text()).toBe(201);
  await page.goto(server.studio("edit/desk/one"));
  await giveToken(page, token);
  const details = page.getByRole("complementary", { name: "Details" });
  const title = details.getByRole("heading", { level: 2 });
  const keyAt = async (what, n) => {
    const { x, y, width } = await what.boundingBox();
    // Keys are as long as the rail is wide, but for what is round them.
    return [x + width / 2, y + width * (0.1 + 0.8 * (n + 0.5)) + (n * 6 * width) / 80];
  };

  const seen = page.locator('[data-pinned-card="rail"]');
  await expect(seen).toBeVisible();
  await page.mouse.click(...(await keyAt(seen, 1)));
  await expect(title).toHaveText("Second");
  await details.getByLabel("Name", { exact: true }).fill("Evening");
  await expect(page.getByRole("navigation", { name: "Pages of the screen" })).toContainText("Evening");
  await details.getByRole("button", { name: "Go to the page" }).click();
  await expect(page).toHaveURL(/#edit\/desk\/two$/);
  await expect(title).toHaveText("Evening");

  await page.mouse.click(...(await keyAt(seen, 2)));
  await expect(title).toHaveText("Lock");
  // With the keys alone: back to the list, and in again.
  await details.getByRole("button", { name: "Back to Page rail" }).focus();
  await page.keyboard.press("Enter");
  await expect(details.getByRole("button", { name: /^Lock Does/ })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(title).toHaveText("Lock");
  await expect(details.getByRole("button", { name: "Back to Page rail" })).toBeFocused();
  await details.getByRole("button", { name: "Remove from the rail" }).click();
  await expect(title).toHaveText("Page rail");
  await page.keyboard.press("Control+z");
  await expect(details.getByRole("button", { name: /^Lock Does/ })).toBeVisible();

  // Delete is about the key that is chosen, and not about the rail.
  await page.mouse.click(...(await keyAt(page.locator('[data-card="rail"]'), 2)));
  await expect(title).toHaveText("Lock");
  await page.keyboard.press("Delete");
  await expect(title).toHaveText("Page rail");
  await expect(details.getByRole("button", { name: /^Lock Does/ })).toBeHidden();
  await page.keyboard.press("Control+z");

  // Pulled by one of its keys it goes to another edge.
  const frame = page.locator('[data-card="rail"]');
  const before = await frame.boundingBox();
  await page.mouse.move(...(await keyAt(frame, 0)));
  await page.mouse.down();
  await page.mouse.move(before.x + before.height * 1.55, before.y + before.height / 2, { steps: 6 });
  await page.mouse.up();
  const saved = async () => (await (await context.request.get(file, { headers })).json()).pinned[0].edge;
  await expect.poll(saved).toBe("right");
});

test("batteries on a rail open what there is to know of all of them, unless the rail says what a touch does", async ({
  page,
}) => {
  const file = (path) => JSON.parse(readFileSync(`builtin/${path}`, "utf8"));
  const device = (name, icon, level, more) => ({ name, icon, level, ...more });
  const small = { heading: false, name: false, note: false, percent: false };
  const on = (id, more) => ({ id, widget: "sidegrid/batteries", settings: small, ...more });
  const pc = await madeUpDisplay({
    screen: { ...screen, pinned: [{ ...screen.pinned[0], rail: [on("usual"), on("own", { tap: { page: "two" } })] }] },
    widgets: { "sidegrid/batteries": file("widgets/batteries/widget.json") },
    known: file("sources/batteries/source.json").values,
    values: {
      batteries: [
        device("Mouse", "mouse", 42, { note: "Charging", state: "ok" }),
        device("Keyboard", "keyboard", 78, { note: "Bluetooth" }),
        device("Headset", "headset", 0, { state: "danger" }),
        device("Controller", "game", null, { note: "Not connected", state: "off" }),
      ],
    },
  });
  try {
    await page.goto(pc.address);
    const details = page.getByRole("dialog", { name: "Details" });
    await page.locator('[data-card="usual"]').click();
    for (const one of ["Mouse", "Keyboard", "Headset", "Controller", "Not connected"])
      await expect(details.getByText(one, { exact: true })).toBeVisible();
    // An empty battery has its number as well.
    await expect(details.locator('[data-part="number"]')).toHaveText(["42", "78", "0"]);
    await details.getByRole("button", { name: "Close" }).click();
    await expect(details).toHaveCount(0);
    await page.locator('[data-card="own"]').click();
    await expect.poll(() => pc.sent.some(([path, { page }]) => path === "/api/touch" && page === "two")).toBe(true);
    await expect(details).toHaveCount(0);
  } finally {
    await pc.remove();
  }
});
