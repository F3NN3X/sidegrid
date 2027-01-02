import { readdirSync, readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { drawn, onPictures, widgets, wrong } from "./pictures.mjs";

onPictures();

/** The screens that a new one can be made from. */
const screens = readdirSync("builtin/screens").map((name) => {
  const text = readFileSync(`builtin/screens/${name}/screen.json`, "utf8");
  return { name, text, pages: JSON.parse(text).pages };
});

test("a ready-made screen names no connection and no address: nobody knows those of whoever takes it", () => {
  for (const { name, text } of screens) expect(text, name).not.toMatch(/"connections?":|:\/\/|\d+\.\d+\.\d+\.\d+/);
});

// Good test, it found this: a preset lost its gauge at its usual size.
test("every preset of a widget is drawn", async ({ page }) => {
  test.setTimeout(300_000);
  const [failed, found] = [[], new Set()];
  page.on("pageerror", (error) => failed.push(error.message));
  page.on("console", (message) => message.type() === "error" && failed.push(message.text()));
  for (const name of widgets) {
    const { presets = [] } = JSON.parse(readFileSync(`builtin/widgets/${name}/widget.json`, "utf8"));
    if (presets.length === 0) continue;
    for (const { id, settings } of [{ id: "", settings: {} }, ...presets]) {
      const chosen = encodeURIComponent(JSON.stringify(settings));
      const said = await wrong(page, `${name}-${id || "usual"}`, `widget=sidegrid/${name}&settings=${chosen}`);
      // As it is it is looked at in picture-themes.spec.mjs.
      if (id) for (const { size, what, sample } of said) found.add(`${name} ${id} ${size} ${what}: ${sample}`);
    }
  }
  expect(failed).toEqual([]);
  expect([...found].sort()).toEqual([]);
});

// Good test, it found this: a widget that grew was not looked at again, and two lines were too many.
test("only what makes room is dropped, and never a graph for a long name", async ({ page }) => {
  const gone = async (widget, size, samples) => {
    const said = await drawn(page, `${widget}-${size}`, `widget=sidegrid/${widget}&sizes=${size}&samples=${samples}`);
    return said.filter(({ what }) => what === "dropped").map(({ of }) => of);
  };
  expect(await gone("system", "900x300", "long")).toEqual([]);
  expect(await gone("system", "1200x700", "long")).toEqual([]);
  expect(await gone("fps", "800x160", "usual")).toEqual(["trend 1"]);
  expect(await gone("cpu", "220x700", "usual")).not.toContain("trend 7");
  // One smaller than its widget is made for is shown when all on it can be read.
  const narrow = await wrong(page, "values-narrow", 'widget=sidegrid/values&sizes=150x400&settings={"columns":1}');
  expect(narrow).toEqual([]);
});

// Good test, it found this: what was made larger stood on the edge of its tile, and the label under it was cut there.
test("text in a tile keeps off its edge", async ({ page }) => {
  for (const [widget, size] of [
    ["glance", "280x72"],
    ["uptime", "280x72"],
    ["on-air", "240x80"],
  ]) {
    const query = `widget=sidegrid/${widget}&sizes=${size}&theme=sidegrid/brutal&samples=usual`;
    await drawn(page, `${widget}-tiles`, query);
    const free = await page.locator(".host").evaluate(({ shadowRoot }) =>
      [...shadowRoot.querySelectorAll("[data-part=tile]")].flatMap((tile) => {
        const box = tile.getBoundingClientRect();
        return [...tile.querySelectorAll(".text, .number")]
          .map((one) => one.getBoundingClientRect())
          .filter(({ height }) => height > 0)
          .flatMap(({ top, bottom }) => [top - box.top, box.bottom - bottom]);
      }),
    );
    expect(free.length, widget).toBeGreaterThan(0);
    expect(Math.min(...free), widget).toBeGreaterThan(3);
  }
  // A graph may reach there, and makes no text smaller.
  const { presets } = JSON.parse(readFileSync("builtin/widgets/strip/widget.json", "utf8"));
  const settings = encodeURIComponent(JSON.stringify(presets.find(({ id }) => id === "menu").settings));
  await drawn(page, "strip-tiles", `widget=sidegrid/strip&sizes=360x210&samples=usual&settings=${settings}`);
  const label = page.locator(".host [data-part=tile] .text").first();
  expect(await label.evaluate((node) => Number.parseFloat(getComputedStyle(node).fontSize))).toBeGreaterThan(13);
});

test("a bar leaves out whole items for want of room, and a wider one never shows fewer", async ({ page }) => {
  const { presets } = JSON.parse(readFileSync("builtin/widgets/strip/widget.json", "utf8"));
  const widths = Array.from({ length: 24 }, (_, i) => 300 + i * 40);
  for (const id of ["usual", "game", "islands"]) {
    const settings = encodeURIComponent(JSON.stringify(presets.find((one) => one.id === id)?.settings ?? {}));
    for (const height of [48, 84]) {
      const sizes = widths.map((width) => `${width}x${height}`).join(",");
      const said = await drawn(
        page,
        `strip-${id}-${height}`,
        `widget=sidegrid/strip&sizes=${sizes}&settings=${settings}&samples=usual`,
      );
      expect(said, `${id} ${height}`).toEqual([]);
      const shown = await page
        .locator(".host")
        .evaluateAll((hosts) =>
          hosts.map(
            ({ shadowRoot }) => [...shadowRoot.querySelectorAll(".item")].filter((one) => one.checkVisibility()).length,
          ),
        );
      expect(shown, `${id} ${height}`).toEqual([...shown].sort((a, b) => a - b));
      expect(shown.at(-1)).toBeGreaterThan(shown[0]);
    }
  }
});

test("every element there is gets drawn", async ({ page }) => {
  const failed = [];
  page.on("pageerror", (error) => failed.push(error.message));
  page.on("console", (message) => message.type() === "error" && failed.push(message.text()));
  // With `big`, which it has from the start, it picks a small layout instead of its view. Its pictures are nobody's, so none is
  // waited for.
  const settings = `settings=${encodeURIComponent('{"big":false}')}`;
  await drawn(page, "everything", `widget=f3nn3x.everything/all&sizes=1600x4000&samples=missing&${settings}`);
  expect(await page.locator(".trouble").count()).toBe(0);
  for (const element of [
    "blocks",
    "chart",
    "clock",
    "compass",
    "sunpath",
    "rings",
    "timeline",
    "toggle",
    "video",
    "web",
  ])
    expect(await page.locator(`.${element}`).count(), element).toBeGreaterThan(0);
  expect(failed).toEqual([]);
});

test("a widget with a script is drawn, also when it has a layout beside the view of its script", async ({ page }) => {
  const settings = `settings=${encodeURIComponent('{"big":false}')}`;
  const failed = await wrong(page, "drawn", `widget=f3nn3x.everything/drawn&sizes=420x260&samples=usual&${settings}`);
  await expect(page.locator('[data-part="heading"]')).toContainText("Drawn");
  await expect(page.locator(".place .number")).toBeVisible();
  failed.push(...(await wrong(page, "memory-map", "widget=f3nn3x.everything/memory-map&samples=usual")));
  await expect(page.locator(".trouble")).toHaveCount(0);
  expect(failed).toEqual([]);
});
