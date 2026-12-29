// The widgets that show OBS or Meld Studio, on a display whose server is made up: neither program is ever asked.
import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";

const read = (path) => JSON.parse(readFileSync(`builtin/${path}`, "utf8"));
const { values: known, commands: declared } = read("sources/onair/source.json");
const kindsOf = (all = {}) => Object.fromEntries(Object.entries(all).map(([name, { type }]) => [name, type]));
const commands = Object.fromEntries(
  Object.entries(declared).map(([name, one]) => [name, { ...one, with: kindsOf(one.with) }]),
);
const named = (as, program, more) => ({
  [`onair.${as}.program`]: program,
  [`onair.${as}.connected`]: true,
  [`onair.${as}.recording`]: false,
  [`onair.${as}.scenes`]: [{ id: `${program}-desk`, name: `Desk in ${program}`, state: "on" }],
  ...more,
});
const live = (as) => ({ [`onair.${as}.streaming`]: true, [`onair.${as}.state`]: "live" });
const off = (as) => ({ [`onair.${as}.streaming`]: false, [`onair.${as}.state`]: "off" });

test("a key is for the program the card shows, and for none when that is another one meanwhile", async ({ page }) => {
  const card = (id, program, x) => ({ id, widget: "sidegrid/stream", at: [x, 0, 1, 1], settings: { program } });
  const display = await madeUpDisplay({
    screen: {
      format: 1,
      title: "Live",
      size: { width: 1400, height: 500 },
      grid: { columns: 2, rows: 1, gap: 8, pad: 8 },
      theme: "sidegrid/classic",
      pages: [{ id: "one", title: "One", cards: [card("auto", "auto", 0), card("meld", "meld", 1)] }],
    },
    widgets: { "sidegrid/stream": read("widgets/stream/widget.json") },
    known,
    values: { ...named("auto", "obs", live("auto")), ...named("meld", "meld", off("meld")) },
    more: { commands },
    said: () => [202],
  });
  try {
    await page.setViewportSize({ width: 1400, height: 500 });
    await page.goto(display.address);
    await expect(page.locator(".body[data-fitted]")).toHaveCount(2);
    const done = () => display.sent.filter(([path]) => path === "/api/do").map(([, body]) => body);
    const on = (id, name) => page.locator(`[data-card="${id}"]`).getByRole("button", { name });
    const end = on("auto", "End stream");

    // OBS ends its stream by itself while the finger is there, and Meld Studio is on air. The key has the same words.
    await end.hover();
    await page.mouse.down();
    await expect(end).toHaveAttribute("data-doing", "hold");
    display.set({ ...named("auto", "meld", live("auto")), ...live("meld") });
    await expect(on("auto", "Desk in meld")).toBeVisible();
    await expect(page.locator(".words-of > p")).toHaveText("Target changed. Check it before retrying.");
    await page.mouse.up();
    expect(done()).toEqual([]);

    // Held again it is for the one that is shown now. Sooner than 80 ms after the last touch it would be a finger that bounces.
    await page.waitForTimeout(90);
    await end.hover();
    await page.mouse.down();
    const stream = (program) => ({ do: "onair.stream", with: { program }, confirmed: true });
    await expect.poll(done).toEqual([stream("meld")]);
    await page.mouse.up();

    // The other card goes on with the program that was chosen for it.
    display.set(named("auto", "obs", live("auto")));
    await expect(on("auto", "Desk in obs")).toBeVisible();
    await on("meld", "Desk in meld").click();
    await on("auto", "Desk in obs").click();
    const scene = (program) => ({ do: "onair.scene", with: { program, scene: `${program}-desk` } });
    await expect.poll(() => done().slice(1)).toEqual([scene("meld"), scene("obs")]);
  } finally {
    await display.remove();
  }
});
