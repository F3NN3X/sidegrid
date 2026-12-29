import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";
import { expect, test } from "@playwright/test";
import { buildPicture } from "../../tools/picture.mjs";

const widgets = readdirSync("builtin/widgets");
/** Set to a folder to have the pictures too. */
const { PICTURES } = process.env;
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css" };
const FROM = "http://pictures.test";

// Each takes minutes on GitHub, where the browser run is shared out over several machines.
test.describe.configure({ mode: "parallel" });

let built;
test.beforeAll(async () => {
  // It asks cargo for the themes, which waits for as long as the Rust steps of the check build something.
  test.setTimeout(300_000);
  built = mkdtempSync(join(tmpdir(), "sidegrid-pictures-"));
  await buildPicture(built);
});
test.afterAll(() => rmSync(built, { recursive: true, force: true }));

/** Draws what the query says, and gives what the page says of it. */
async function drawn(page, name, query) {
  await page.goto(`${FROM}/picture/index.html?${query}`);
  const said = await page.evaluate(() => window.pictures);
  if (PICTURES) await page.locator("#app").screenshot({ path: join(PICTURES, `${name}.png`) });
  return said;
}

/** What is wrong with it. What is dropped had no room, and only a name that nobody could have foreseen may be cut. */
const isWrong = ({ what, sample }) => !["dropped", "later"].includes(what) && !(what === "cut" && sample === "long");
const wrong = async (...asked) => (await drawn(...asked)).filter(isWrong);

test.beforeEach(async ({ page }) => {
  // It asks nobody for anything: what isn't in the folder isn't there.
  await page.route("**/*", (route) => {
    const { origin, pathname } = new URL(route.request().url());
    if (origin !== FROM) return route.abort();
    return route.fulfill({ body: readFileSync(join(built, pathname)), contentType: TYPES[extname(pathname)] });
  });
});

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

test("a price without a currency is shown as a cost, with nothing missing in front of it", async ({ page }) => {
  for (const [currency, shown] of [
    [null, "Cost 0.37"],
    ["€", "€ 0.37"],
  ]) {
    const values = encodeURIComponent(JSON.stringify({ "energy.currency": currency, "energy.today.cost": 0.37 }));
    for (const size of ["180x120", "340x300"]) {
      await drawn(page, "energy-cost", `widget=sidegrid/energy&samples=usual&sizes=${size}&values=${values}`);
      await expect(page.locator("#app")).toContainText(shown);
      await expect(page.locator("#app")).not.toContainText("–");
    }
  }
});

test("the dot with a light's color stays round where there is little room", async ({ page }) => {
  await drawn(page, "pc-lights", "widget=sidegrid/pc-lights");
  const dots = await page
    .locator(".swatch")
    .evaluateAll((all) => all.map((dot) => [dot.offsetWidth, dot.offsetHeight]));
  expect(dots.length).toBeGreaterThan(5);
  expect(dots.filter(([width, height]) => Math.abs(width - height) > 1)).toEqual([]);
});

test("a key of a deck is as the theme has it until something is chosen for it", async ({ page }) => {
  const tiles = async (settings) => {
    const chosen = encodeURIComponent(JSON.stringify(settings));
    await drawn(page, "deck-keys", `widget=sidegrid/deck&samples=usual&sizes=480x300&settings=${chosen}`);
    return page.locator('[data-part="tile"]').evaluateAll((all) =>
      all.map((key) => {
        const own = ["data-gloss", "data-press", "data-box", "data-inner"].filter((name) => key.hasAttribute(name));
        return { own, inner: key.style.getPropertyValue("--inner") };
      }),
    );
  };
  const usual = await tiles({});
  expect(usual.length).toBeGreaterThan(3);
  expect(usual).toEqual(usual.map(() => ({ own: [], inner: "" })));
  const [chosen] = await tiles({ frame: "thin", gloss: "soft", press: "dip" });
  expect(chosen.own).toEqual(["data-gloss", "data-press", "data-box", "data-inner"]);
});

test("the width of a channel is that of its meter, and never more than there is", async ({ page }) => {
  /** The meters, each with the room it has, at this width of a channel. */
  const metersAt = async (widget, wide, size, more) => {
    const settings = encodeURIComponent(JSON.stringify({ view: "strips", wide, ...more }));
    await drawn(
      page,
      `${widget}-${wide}`,
      `widget=sidegrid/${widget}&samples=usual&sizes=${size}&settings=${settings}`,
    );
    return page.locator(".meter[data-upright]").evaluateAll((all) =>
      all.map((meter) => {
        const [own, row] = [meter, meter.parentElement].map((node) => node.getBoundingClientRect());
        return { width: own.width, isInside: own.left >= row.left - 0.5 && own.right <= row.right + 0.5 };
      }),
    );
  };
  for (const widget of ["mix", "volumes"])
    for (const more of [{ faders: false }, {}]) {
      const widths = [];
      for (const wide of [48, 58, 80, 140]) {
        const all = await metersAt(widget, wide, "900x300", more);
        expect(all.length).toBeGreaterThan(0);
        expect(all.every(({ isInside }) => isInside)).toBe(true);
        widths.push(all[0].width);
        const narrow = await metersAt(widget, wide, "240x300", more);
        expect(narrow.every(({ isInside }) => isInside)).toBe(true);
      }
      for (const [i, width] of widths.slice(1).entries()) expect(width).toBeGreaterThan(widths[i] + 3);
    }
  // With numbers on both, there is little to share.
  for (const [wide, numbers, size] of [
    [48, false, "480x300"],
    [60, true, "360x400"],
    [70, true, "360x400"],
  ]) {
    const settings = encodeURIComponent(JSON.stringify({ view: "strips", axis: true, numbers, wide }));
    const query = `widget=sidegrid/mix&samples=usual&sizes=${size}&settings=${settings}`;
    expect(await wrong(page, `mix-numbers-${wide}`, query)).toEqual([]);
  }
});

test("a filled field and a dial have room for what is on them, in a volume control and in a mixer", async ({
  page,
}) => {
  const failed = [];
  for (const knob of ["fill", "dial"])
    for (const [widget, sizes, more] of [
      ["one-sound", "170x120,170x190,180x260,420x240", { view: "both" }],
      ["one-sound", "170x200,300x400", {}],
      ["mix", "480x300,900x420", { view: "strips", numbers: true }],
      ["volumes", "480x300,900x420", { view: "strips" }],
    ]) {
      const settings = encodeURIComponent(JSON.stringify({ knob, ...more }));
      const query = `widget=sidegrid/${widget}&samples=usual,trouble&sizes=${sizes}&settings=${settings}`;
      failed.push(...(await wrong(page, `${widget}-${knob}-${sizes.length}`, query)));
      expect(await page.locator(`.slide[data-style="${knob}"]`).count(), widget).toBeGreaterThan(0);
    }
  expect(failed).toEqual([]);
});

test("what a card is there for stays where there is little room", async ({ page }) => {
  const bars = (parts) =>
    page.locator(parts).evaluateAll((all) => all.map((bar) => Math.round(bar.getBoundingClientRect().width)));
  // The bars of a meter, when it and the fader have their numbers.
  const both = encodeURIComponent(JSON.stringify({ view: "strips", axis: true, numbers: true }));
  await drawn(page, "mix-both", `widget=sidegrid/mix&samples=usual&sizes=480x300&settings=${both}`);
  const own = await bars('.meter[data-upright] > .side > [data-part="bar"]');
  expect(own.length).toBeGreaterThan(3);
  expect(Math.min(...own)).toBeGreaterThan(5);
  // How far a track is.
  for (const size of ["640x140", "640x155"]) {
    await drawn(page, `playing-${size}`, `widget=sidegrid/now-playing&samples=usual&sizes=${size}`);
    expect(Math.max(0, ...(await bars(".bar")))).toBeGreaterThan(100);
  }
});

/** The themes the checker is tried on, as their packages have them. */
const THEMES = ["f3nn3x.cyberspec/cyberspec", "f3nn3x.anime/anime"];
/** The screens that a new one can be made from. */
const screens = readdirSync("builtin/screens").map((name) => {
  const text = readFileSync(`builtin/screens/${name}/screen.json`, "utf8");
  return { name, text, pages: JSON.parse(text).pages };
});

test("a ready-made screen names no connection and no address: nobody knows those of whoever takes it", () => {
  for (const { name, text } of screens) expect(text, name).not.toMatch(/"connections?":|:\/\/|\d+\.\d+\.\d+\.\d+/);
});

test("every ready-made screen has room for all on it, in each theme", async ({ page }) => {
  test.setTimeout(300_000);
  const failed = [];
  page.on("pageerror", (error) => failed.push(error.message));
  page.on("console", (message) => message.type() === "error" && failed.push(message.text()));
  for (const { name, pages } of screens)
    for (const { id } of pages)
      for (const theme of ["sidegrid/classic", "sidegrid/classic&palette=light", ...THEMES]) {
        const worn = theme.split(/[/=]/).at(-1);
        const all = await drawn(page, `${name}-${id}-${worn}`, `screen=sidegrid/${name}&page=${id}&theme=${theme}`);
        // It was made for just these cards, so with usual values nothing on them has to go.
        const said = all.filter((one) => isWrong(one) || (one.what === "dropped" && one.sample === "usual"));
        // What a theme itself lacks is said of every widget below.
        failed.push(...said.filter(({ what }) => what !== "plain").map((one) => ({ ...one, page: id, theme })));
      }
  expect(failed).toEqual([]);
});

/**
 * What a preset has no room for, or shows badly, in Classic, and the layouts that are on no picture: both held to exactly these, as NO_ROOM
 * below.
 */
const PRESETS = JSON.parse(readFileSync("tests/e2e/picture.presets.json", "utf8"));

test("every preset of a widget is drawn, and every layout has one", async ({ page }) => {
  test.setTimeout(300_000);
  const [failed, found, unseen] = [[], new Set(), []];
  page.on("pageerror", (error) => failed.push(error.message));
  page.on("console", (message) => message.type() === "error" && failed.push(message.text()));
  for (const name of widgets) {
    const { presets = [], layouts = {} } = JSON.parse(readFileSync(`builtin/widgets/${name}/widget.json`, "utf8"));
    if (presets.length === 0 && Object.keys(layouts).length === 0) continue;
    const seen = new Set();
    for (const { id, settings } of [{ id: "", settings: {} }, ...presets]) {
      const chosen = encodeURIComponent(JSON.stringify(settings));
      const said = await wrong(page, `${name}-${id || "usual"}`, `widget=sidegrid/${name}&settings=${chosen}`);
      // As it is it was looked at above.
      if (id) for (const { size, what, sample } of said) found.add(`${name} ${id} ${size} ${what}: ${sample}`);
      for (const layout of await page.evaluate(() => window.layouts)) seen.add(layout);
    }
    for (const layout of Object.keys(layouts)) if (!seen.has(layout)) unseen.push(`${name}: ${layout} is not drawn`);
  }
  expect(failed).toEqual([]);
  expect({ wrong: [...found].sort(), layouts: unseen }).toEqual(PRESETS);
});

/**
 * What a theme that writes wider has no room for: the theme, the widget, its size and what, and with which values. It is held to exactly
 * these, so one more is a fault, and one that is gone is taken off the list.
 */
const NO_ROOM = JSON.parse(readFileSync("tests/e2e/picture.no-room.json", "utf8"));
/** What of these themes is still drawn in a plain way, or not at all, held to exactly this as well. */
const PLAIN = JSON.parse(readFileSync("tests/e2e/picture.plain.json", "utf8"));
const ROOMY = new Set(["dropped", "cut", "too small"]);

test("every widget is drawn in the other themes, with all the theme says that the page knows", async ({ page }) => {
  test.setTimeout(300_000);
  const [failed, noRoom, plain] = [[], new Map(), new Set()];
  const sort = (theme, widget, said) => {
    for (const one of said) {
      if (one.what === "plain") plain.add(`${theme} ${one.of}`);
      else if (one.what === "later") plain.add(`${widget} ${one.of}`);
      else if (!ROOMY.has(one.what)) failed.push(one);
      else {
        const key = `${theme} ${widget} ${one.size} ${one.what}`;
        noRoom.set(key, (noRoom.get(key) ?? new Set()).add(one.sample));
      }
    }
  };
  page.on("pageerror", (error) => failed.push(error.message));
  page.on("console", (message) => message.type() === "error" && failed.push(message.text()));
  for (const theme of THEMES) {
    const name = theme.split("/")[1];
    for (const widget of widgets) {
      const said = await drawn(page, `${widget}-${name}`, `widget=sidegrid/${widget}&theme=${theme}`);
      sort(name, widget, said);
    }
    const said = await drawn(page, `desk-${name}`, `desk=1&samples=usual&theme=${theme}`);
    sort(name, "desk", said);
  }
  expect(failed).toEqual([]);
  expect([...noRoom].map(([key, samples]) => `${key}: ${[...samples].sort().join(", ")}`).sort()).toEqual(NO_ROOM);
  expect([...plain].sort()).toEqual(PLAIN);
  expect(await wrong(page, "desk-classic", "desk=1&samples=usual")).toEqual([]);
});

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

test("where a little is still missing for a text, the next one to go goes too", async ({ page }) => {
  // Without the light "Recording" nearly has its room, and without the time all of it.
  const light = encodeURIComponent(JSON.stringify({ light: true }));
  const said = await drawn(
    page,
    "on-air-light",
    `widget=sidegrid/on-air&theme=sidegrid/like-android&sizes=120x56&samples=long&settings=${light}`,
  );
  expect(said.filter(({ what }) => what === "cut")).toEqual([]);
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

test("a list that leaves out what has no room never makes its texts small to show one more", async ({ page }) => {
  await drawn(page, "forecast-days", "widget=sidegrid/forecast&sizes=300x200,260x200,200x240&samples=usual");
  const sizes = await page
    .locator(".host")
    .evaluateAll((hosts) =>
      hosts.map(({ shadowRoot }) => Number(shadowRoot.querySelector(".body").style.getPropertyValue("--number"))),
    );
  expect(sizes).toHaveLength(3);
  for (const size of sizes) expect(size).toBeGreaterThan(0.75);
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

test("a graph of a value that is many readings itself is drawn", async ({ page }) => {
  await drawn(page, "forecast-hours", "widget=sidegrid/forecast&sizes=756x432&samples=usual");
  const line = await page.locator(".trend .line").first().getAttribute("d");
  expect(line?.split("L").length).toBeGreaterThan(20);
});
