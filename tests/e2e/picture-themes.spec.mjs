import { expect, test } from "@playwright/test";
import { onPictures, widgets, wrong } from "./pictures.mjs";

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
for (const theme of THEMES) {
  const name = theme.split("/")[1];
  // Good test, it found this: a name was cut off inside a gauge in wider themes.
  test(`every widget is drawn in the other themes, with all the theme says that the page knows: ${name}`, async ({
    page,
  }) => {
    test.setTimeout(300_000);
    const failed = [];
    page.on("pageerror", (error) => failed.push(error.message));
    page.on("console", (message) => message.type() === "error" && failed.push(message.text()));
    for (const widget of widgets)
      failed.push(...(await wrong(page, `${widget}-${name}`, `widget=sidegrid/${widget}&theme=${theme}`)));
    failed.push(...(await wrong(page, `desk-${name}`, `desk=1&samples=usual&theme=${theme}`)));
    expect(failed).toEqual([]);
  });
}

test("a desk is drawn in Classic with nothing wrong on it", async ({ page }) => {
  expect(await wrong(page, "desk-classic", "desk=1&samples=usual")).toEqual([]);
});
