// What a display shows while its touch is set up: node tools/look.mjs targets
// Each step in the words of the studio, on a wide panel, on one that stands upright, and on a small one.
import { mkdirSync, rmSync } from "node:fs";
import { chromium } from "@playwright/test";
import { build } from "vite";
import { madeUpDisplay } from "../../tests/e2e/made-up-display.mjs";
import * as steps from "../../web/studio/pick/touch/steps.ts";

const OUT = "target/look-targets";
const SIZES = [
  { width: 1920, height: 550 },
  { width: 550, height: 1920 },
  { width: 800, height: 480 },
];
const one = { port: "a", usb: "222A:0001", ready: true };
const usb = (at, more) => ({ at, fingers: 1, usb: true, ...more });
const after = (now, ...touches) => touches.reduce((one, touch) => steps.touched(one, touch), now);
const windows = steps.begin(undefined, [{ ...one, ready: false }]);
const circles = steps.begin(undefined, [one]);
const points = after(circles, usb([0.15, 0.2]), usb([0.85, 0.2]));
const last = after(points, usb([0.1, 0.1]), usb([0.9, 0.1]), usb([0.9, 0.9]));
const button = after(last, usb([0.1, 0.9]));
const SHOWN = {
  windows: steps.shown(windows),
  driver: steps.shown(steps.notWindows(windows, [{ ...one, ready: false }])),
  "circles-1": steps.shown(circles),
  "circles-2": steps.shown(after(circles, usb([0.15, 0.2]))),
  "circles-fingers": steps.shown(after(circles, usb([0.15, 0.2], { fingers: 2 }))),
  "points-1": steps.shown(points),
  "points-3": steps.shown(after(points, usb([0.1, 0.1]), usb([0.9, 0.1]))),
  "points-4": steps.shown(last),
  try: steps.shown(button),
  "try-held": steps.shown(after(button, usb([0.35, 0.62]))),
  missing: steps.shown(points, { state: "missing" }),
  off: steps.shown(points, { off: true }),
  done: steps.shown(after(button, usb([0.35, 0.62], { pressed: true }))),
};

/** What of it is cut off, or lies over something else. */
function looked() {
  const found = [];
  const boxes = [...document.querySelectorAll(".targets h1, .targets p, .targets .circle, .targets button")].map(
    (node) => ({
      name: node.className || node.localName,
      box: node.getBoundingClientRect(),
    }),
  );
  for (const { name, box } of boxes)
    if (box.left < 0 || box.top < 0 || box.right > innerWidth || box.bottom > innerHeight)
      found.push(`${name} is cut off`);
  boxes.forEach((a, i) => {
    for (const b of boxes.slice(i + 1)) {
      const isApart =
        a.box.right <= b.box.left ||
        b.box.right <= a.box.left ||
        a.box.bottom <= b.box.top ||
        b.box.bottom <= a.box.top;
      if (!isApart) found.push(`${a.name} and ${b.name} lie over each other`);
    }
  });
  return found;
}

export async function lookTargets() {
  await build({ logLevel: "warn" });
  rmSync(OUT, { recursive: true, force: true });
  mkdirSync(OUT, { recursive: true });
  const browser = await chromium.launch();
  try {
    for (const size of SIZES) {
      const screen = {
        ...{ format: 1, title: "Bar", size, grid: { columns: 2, rows: 2 }, theme: "sidegrid/classic" },
        pages: [{ id: "one", title: "One", cards: [] }],
      };
      const display = await madeUpDisplay({ screen, widgets: {}, known: {}, values: {} });
      const page = await browser.newPage({ viewport: size, reducedMotion: "reduce" });
      await page.goto(display.address);
      await page.locator(".stage").waitFor();
      // Its name, which goes by itself.
      for (const [name, title] of [
        ["name", "Desk"],
        ["name-long", "The long one in the living room behind the sofa"],
      ]) {
        display.say("name", { title });
        await page.locator(".name", { hasText: title }).waitFor();
        await page.screenshot({ path: `${OUT}/${name}-${size.width}x${size.height}.png` });
      }
      await page.locator(".name").waitFor({ state: "detached" });
      for (const [name, { panel, ...show }] of Object.entries(SHOWN)) {
        display.say("setup", { show });
        await page.locator(".targets h1", { hasText: show.say }).waitFor();
        await page.locator(".targets p", { hasText: show.about }).waitFor();
        await page.screenshot({ path: `${OUT}/${name}-${size.width}x${size.height}.png` });
        for (const what of await page.evaluate(looked)) console.log(`${name}-${size.width}x${size.height}: ${what}`);
      }
      await page.close();
      await display.remove();
    }
    console.log(`${Object.keys(SHOWN).length * SIZES.length} pictures in ${OUT}`);
  } finally {
    await browser.close();
  }
}
