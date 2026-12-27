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

const file = (path) => JSON.parse(readFileSync(`builtin/${path}`, "utf8"));
const device = (name, icon, level, more) => ({ name, icon, level, ...more });
const devices = [
  device("Mouse", "mouse", 42, { note: "Charging", state: "ok" }),
  device("Keyboard", "keyboard", 78, { note: "Bluetooth" }),
  device("Headset", "headset", 0, { state: "danger" }),
  device("Controller", "game", null, { note: "Not connected", state: "off" }),
];
const small = { heading: false, name: false, note: false, percent: false };
const batteries = (id, settings, more) => ({
  id,
  widget: "sidegrid/batteries",
  settings: { ...small, ...settings },
  ...more,
});
const withBatteries = (more, list = devices) =>
  madeUpDisplay({
    screen: { ...screen, ...more },
    widgets: { "sidegrid/batteries": file("widgets/batteries/widget.json") },
    known: file("sources/batteries/source.json").values,
    values: { batteries: list },
  });

test("batteries on a rail open what there is to know of all of them, until somebody closes that", async ({ page }) => {
  const own = batteries("own", {}, { tap: { page: "two" } });
  const more = Array.from({ length: 8 }, (_, i) => device(`Example ${i + 1}`, "phone", 50 + i));
  const pc = await withBatteries({ pinned: [{ ...screen.pinned[0], rail: [batteries("usual"), own] }] }, [
    ...devices,
    ...more,
  ]);
  try {
    await page.goto(pc.address);
    const details = page.getByRole("dialog", { name: "Details" });
    const one = (name) => details.getByText(name, { exact: true });
    await page.locator('[data-card="usual"]').click();
    for (const said of ["Mouse", "Keyboard", "Headset", "Controller", "Not connected"])
      await expect(one(said)).toBeVisible();
    // An empty battery has its number as well, and one that isn't connected has none.
    await expect(details.locator('[data-part="number"]')).toHaveCount(11);
    await expect(details.locator('[data-part="number"]').nth(2)).toHaveText("0");
    // All others are there to be scrolled to.
    await expect(details.getByText(/more$/)).toBeHidden();
    await expect(one("Example 8")).not.toBeInViewport();
    await details.locator(".rows").hover();
    await page.mouse.wheel(0, 3000);
    await expect(one("Example 8")).toBeInViewport({ ratio: 1 });

    // It is about all of them, so it stays without the first, and without any.
    pc.set({ batteries: more });
    await expect(one("Mouse")).toHaveCount(0);
    await expect(one("Example 1")).toBeAttached();
    pc.set({ batteries: null });
    await expect(one("Example 1")).toHaveCount(0);
    await expect(details).toBeVisible();
    await details.getByRole("button", { name: "Close" }).click();
    await expect(details).toHaveCount(0);
    pc.set({ batteries: devices });
    await expect(page.locator('[data-card="usual"] .symbol').first()).toBeVisible();
    await expect(details).toHaveCount(0);

    await page.locator('[data-card="own"]').click();
    await expect.poll(() => pc.sent.some(([path, { page }]) => path === "/api/touch" && page === "two")).toBe(true);
    await expect(details).toHaveCount(0);
  } finally {
    await pc.remove();
  }
});

test("batteries stand side by side on a rail that lies, and keep their view everywhere else", async ({ page }) => {
  const keys = Array.from({ length: 5 }, (_, i) => ({
    id: `k${i}`,
    title: `K${i}`,
    icon: "star",
    tap: { do: "screen.lock" },
  }));
  const views = ["list", "pills", "ring", "blocks"].map((view) => batteries(view, { view }));
  const pinned = (size) => [
    { id: "low", edge: "bottom", size, rail: views },
    { id: "left", edge: "left", size: 80, rail: [...keys, batteries("upright", { view: "ring" })] },
  ];
  const [first, second] = screen.pages;
  const pages = [{ ...first, cards: [batteries("card", { view: "ring" }, { at: [0, 0, 1, 1] })] }, second];
  const pc = await withBatteries({ pages, grid: { columns: 5, rows: 4, gap: 8, pad: 8 }, pinned: pinned(80) });
  const sideBySide = async (id) => {
    const symbols = page.locator(`[data-card="${id}"] .item:not([data-beyond]) .symbol`);
    await expect(symbols.first()).toBeVisible();
    await expect(page.locator(`[data-card="${id}"] .gauge`)).toHaveCount(0);
    const boxes = await page
      .locator(`[data-card="${id}"] .item:not([data-beyond])`)
      .evaluateAll((all) => all.map((one) => one.getBoundingClientRect().top));
    expect(boxes.length).toBeGreaterThan(1);
    expect(boxes[1]).toBe(boxes[0]);
  };
  try {
    // As it was made, and 1.2 times as large.
    for (const k of [1, 1.2]) {
      await page.setViewportSize({ width: 800 * k, height: 480 * k });
      await page.goto(pc.address);
      for (const id of ["list", "pills", "ring", "blocks"]) await sideBySide(id);
      await expect(page.locator('[data-card="card"] .gauge').first()).toBeAttached();
      // Its rail is full, and it is as low there as the rail is wide.
      expect((await page.locator('[data-card="upright"]').boundingBox()).height / k).toBeCloseTo(80, 0);
      await expect(page.locator('[data-card="upright"] .gauge').first()).toBeVisible();
      if (process.env.PICTURES) await page.screenshot({ path: `${process.env.PICTURES}/rail-${k}.png` });
    }
    pc.put({ screen: { ...screen, pages, grid: { columns: 5, rows: 4, gap: 8, pad: 8 }, pinned: pinned(120) } });
    await expect(page.locator('[data-card="ring"] .gauge').first()).toBeVisible();
    for (const id of ["list", "pills"]) await sideBySide(id);
    if (process.env.PICTURES) await page.screenshot({ path: `${process.env.PICTURES}/rail-120.png` });
  } finally {
    await pc.remove();
  }
});
