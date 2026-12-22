import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { madeUpPc } from "./made-up.mjs";

let pc;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  pc = await madeUpPc();
});

test.afterAll(() => pc?.remove());

const card = (id, widget, at) => ({ id, widget, at });
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 1280, height: 480 },
  grid: { columns: 12, rows: 6, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pinned: [{ id: "rail", edge: "left", size: 64, rail: [{ pages: true }] }],
  pages: [
    {
      id: "pc",
      title: "PC",
      cards: [
        card("glance", "sidegrid/glance", [0, 0, 6, 2]),
        // Without a value yet, and one of a sensor that comes later.
        { ...card("empty", "sidegrid/value", [6, 0, 2, 2]), settings: { value: "" } },
        { ...card("pump", "sidegrid/value", [8, 0, 2, 2]), settings: { value: "sensors.libre.pump-0" } },
        card("named", "mine/named", [10, 0, 2, 2]),
        card("history", "sidegrid/history", [0, 2, 6, 4]),
        card("cpu", "sidegrid/cpu", [6, 2, 6, 4]),
      ],
    },
    {
      id: "trouble",
      title: "Trouble",
      cards: [
        card("broken", "mine/broken", [0, 0, 4, 6]),
        card("missing", "nobody.gauges/dial", [4, 0, 4, 6]),
        card("whole", "sidegrid/value", [8, 0, 4, 3]),
        card("there", "mine/there", [8, 3, 4, 3]),
      ],
    },
  ],
};
const widget = { format: 1, title: "Mine", icon: "cpu", view: { text: "Whole" } };
/** The time and the day at a place that is far from every PC that runs this. */
const ZONE = "Pacific/Kiritimati";
const there = {
  ...widget,
  view: {
    col: [
      { text: "Down", state: "down" },
      { stat: "now", zone: ZONE },
      { text: "{now:weekday}", zone: ZONE },
    ],
  },
};
const named = { ...widget, view: { text: "{cpu.name}", size: "L" } };

/** Everything in a card, each with a mark; and how many of them there still are. */
const mark = (node) => {
  const all = [...node.querySelectorAll("*")];
  for (const one of all) one.marked = true;
  return all.length;
};
const marked = (node) => [...node.querySelectorAll("*")].filter((one) => one.marked).length;

test("a display draws a page with live values, and builds nothing again for them", async ({ page }) => {
  const said = [];
  const put = async (screen) => {
    const etag = saved && { "if-match": saved };
    const answer = await pc.ask("PUT", "api/files/screens/desk", screen, etag || { "if-none-match": "*" });
    saved = answer.headers.get("etag");
  };
  let saved;
  page.on("console", (message) => message.type() === "error" && said.push(message.text()));
  await page.setViewportSize({ width: 1280, height: 480 });
  await pc.start();
  for (const [name, one] of Object.entries({ broken: widget, named, there })) {
    const folder = join(pc.server.folder, "mine/widgets", name);
    mkdirSync(folder, { recursive: true });
    writeFileSync(join(folder, "widget.json"), JSON.stringify(one));
  }
  await put(screen);
  // The server gives out nothing that the checker finds wrong. This is a widget that is newer than the page.
  let lack = "missing";
  let readings = 0;
  page.on("request", (request) => request.url().includes("/api/history") && readings++);
  await page.route("**/api/screen", async (route) => {
    const answer = await route.fetch();
    const own = await answer.json();
    if (own.widgets?.["mine/broken"]) own.widgets["mine/broken"].view = { col: [{ hologram: "cpu.load" }] };
    if (own.lacks) own.lacks["nobody.gauges"] = lack;
    await route.fulfill({ response: answer, json: own });
  });

  await page.goto(pc.server.display());
  const code = await page.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent();
  await pc.letIn(code, "Tablet", "mine/desk");
  const [glance, history, cpu] = ["glance", "history", "cpu"].map((id) => page.locator(`[data-card="${id}"]`));
  await expect(glance.locator('[data-state="normal"]').first()).toHaveText("42");
  await expect(cpu).toContainText("4.65");
  await expect(cpu).toContainText("Example 9");
  await expect(history).toContainText("Last 5 minutes");

  // The one without a value keeps none of the others from theirs, and what came after the first look has the room it needs.
  await expect(page.locator('[data-card="empty"] .number [data-part="number"]')).toHaveText("–");
  const name = page.locator('[data-card="named"] .text');
  await expect(name).toHaveText("Example 9");
  const cut = (node) => node.scrollWidth - node.clientWidth;
  expect(await name.evaluate(cut)).toBeLessThanOrEqual(0);
  const pump = page.locator('[data-card="pump"]');
  await expect(pump).toContainText("sensors.libre.pump-0");
  pc.now.pump = 7;
  await expect(pump).toContainText("Example pump", { timeout: 15_000 });
  await expect(pump.locator('.number [data-part="unit"]').first()).toHaveText("W");

  // One value after another goes into the same nodes, at the same size.
  const fits = await page.locator(".host").getAttribute("data-fits");
  const all = await cpu.evaluate(mark);
  expect(all).toBeGreaterThan(20);
  for (let i = 1; i <= 9; i++) {
    Object.assign(pc.now, {
      load: 50 + i,
      temp: 60 + i,
      power: 90 + i,
      clock: 4000 + i * 60,
      graphics: 30 + i,
      down: i * 1e6,
    });
    await expect(glance.locator('[data-part="number"]').first()).toHaveText(String(50 + i));
  }
  await expect(cpu.locator('[data-part="number"]').first()).toHaveText("59");
  expect(await cpu.evaluate(marked)).toBe(all);
  expect(await page.locator(".host").getAttribute("data-fits")).toBe(fits);

  // One that is only moved is the same one still, and asks for nothing again.
  const asked = readings;
  const [first] = screen.pages;
  const moved = first.cards.map((one) => (one.id === "cpu" ? { ...one, at: [6, 3, 6, 3] } : one));
  const before = await cpu.boundingBox();
  await put({ ...screen, pages: [{ ...first, cards: moved }, screen.pages[1]] });
  await expect.poll(async () => (await cpu.boundingBox()).y).toBeGreaterThan(before.y);
  expect(await cpu.evaluate(marked)).toBe(all);
  expect(readings).toBe(asked);

  // Hot: what it means goes with it.
  pc.now.load = 97;
  await expect(cpu.locator('[data-state="danger"]')).toHaveText("97");

  await history.getByRole("button", { name: "Memory" }).click();
  await expect(history.locator('.number [data-part="number"]').first()).toHaveText("47");
  await expect(history.locator('[data-state="current"]')).toHaveText("Memory");

  await pc.server.kill();
  await expect(page.getByText("Not connected.")).toBeVisible({ timeout: 15_000 });
  await expect(cpu.locator("[data-old]").first()).toBeVisible({ timeout: 15_000 });
  pc.now.load = 12;
  await pc.start();
  await expect(cpu.locator('[data-part="number"]').first()).toHaveText("12", { timeout: 15_000 });
  await expect(page.getByText("Not connected.")).toBeHidden();
  await expect(cpu.locator("[data-old]")).toHaveCount(0);

  await page.getByRole("button", { name: "Trouble" }).click();
  await expect(page.locator('[data-card="broken"]')).toHaveText(
    "This widget has something that Sidegrid doesn't know: hologram.",
  );
  await expect(page.locator('[data-card="missing"]')).toContainText("Install it in Sidegrid.");
  // A card that couldn't be drawn says what is so now.
  lack = "unfit";
  await put({ ...screen, title: "Desk 2" });
  await expect(page.locator('[data-card="missing"]')).toContainText("isn't used with the version");
  await expect(page.locator('[data-card="whole"]')).toContainText("12");
  const inZone = (options) => new Intl.DateTimeFormat("en-GB", { ...options, timeZone: ZONE }).format(Date.now());
  const far = page.locator('[data-card="there"]');
  await expect(async () => {
    const time = inZone({ hour: "2-digit", minute: "2-digit" });
    await expect(far.locator('.stat [data-part="number"]')).toHaveText(time, { timeout: 500 });
    await expect(far.locator(".text").last()).toHaveText(inZone({ weekday: "long" }), { timeout: 500 });
  }).toPass({ timeout: 10_000 });
  // Which way something went has a colour, and the card stays as calm as it was.
  const down = far.locator('.text[data-state="down"]');
  await expect(down).toHaveText("Down");
  expect(await down.evaluate((node) => getComputedStyle(node).color)).toBe("rgb(255, 107, 94)");
  await expect(far).not.toHaveAttribute("data-state");
  expect(said.filter((text) => /Content Security Policy|Refused/.test(text))).toEqual([]);
});
