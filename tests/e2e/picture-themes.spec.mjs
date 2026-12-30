import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { drawn, onPictures, widgets, wrong } from "./pictures.mjs";

onPictures();

// Good test, it found this: an address was cut off in a small frame.
test("every widget has room for what it shows, from its least size on", async ({ page }) => {
  test.setTimeout(300_000);
  const failed = [];
  page.on("pageerror", (error) => failed.push(error.message));
  page.on("console", (message) => message.type() === "error" && failed.push(message.text()));
  expect(widgets.length).toBeGreaterThan(20);
  for (const name of widgets) {
    failed.push(...(await wrong(page, name, `widget=sidegrid/${name}`)));
    failed.push(...(await wrong(page, `${name}-light`, `widget=sidegrid/${name}&palette=light&samples=usual,trouble`)));
  }
  expect(failed).toEqual([]);
});

/** The themes the checker is tried on, as their packages have them. */
const THEMES = ["f3nn3x.cyberspec/cyberspec", "f3nn3x.anime/anime"];
/**
 * What a theme that writes wider has no room for: the theme, the widget, its size and what, and with which values. It is held to exactly
 * these, so one more is a fault, and one that is gone is taken off the list.
 */
const NO_ROOM = JSON.parse(readFileSync("tests/e2e/picture.no-room.json", "utf8"));
/** What of these themes is still drawn in a plain way, or not at all, held to exactly this as well. */
const PLAIN = JSON.parse(readFileSync("tests/e2e/picture.plain.json", "utf8"));
const ROOMY = new Set(["dropped", "cut", "too small"]);

for (const theme of THEMES) {
  const name = theme.split("/")[1];
  const ofIt = (all) => all.filter((line) => line.startsWith(`${name} `));

  // Good test, it found this: a name was cut off inside a gauge in wider themes.
  test(`every widget is drawn in the other themes, with all the theme says that the page knows: ${name}`, async ({
    page,
  }) => {
    test.setTimeout(300_000);
    const [failed, noRoom, plain] = [[], new Map(), new Set()];
    const sort = (widget, said) => {
      for (const one of said) {
        if (one.what === "plain") plain.add(`${name} ${one.of}`);
        else if (one.what === "later") plain.add(`${name} ${widget} ${one.of}`);
        else if (!ROOMY.has(one.what)) failed.push(one);
        else {
          const key = `${name} ${widget} ${one.size} ${one.what}`;
          noRoom.set(key, (noRoom.get(key) ?? new Set()).add(one.sample));
        }
      }
    };
    page.on("pageerror", (error) => failed.push(error.message));
    page.on("console", (message) => message.type() === "error" && failed.push(message.text()));
    for (const widget of widgets)
      sort(widget, await drawn(page, `${widget}-${name}`, `widget=sidegrid/${widget}&theme=${theme}`));
    sort("desk", await drawn(page, `desk-${name}`, `desk=1&samples=usual&theme=${theme}`));
    expect(failed).toEqual([]);
    const found = [...noRoom].map(([key, samples]) => `${key}: ${[...samples].sort().join(", ")}`);
    expect(found.sort()).toEqual(ofIt(NO_ROOM));
    expect([...plain].sort()).toEqual(ofIt(PLAIN));
  });
}

test("a desk is drawn in Classic with nothing wrong on it", async ({ page }) => {
  expect(await wrong(page, "desk-classic", "desk=1&samples=usual")).toEqual([]);
});
