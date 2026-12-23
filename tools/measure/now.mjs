// This version, with its own server on a folder of its own and sensors of a PC that never was.
import { cpSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { madeUpPc } from "../../tests/e2e/made-up.mjs";
import { opened } from "./page.mjs";

/** The first size is found: there is a widget to see. */
export const FIRST = ".host[data-fits]";
const FIXTURE = new URL("../../crates/sidegrid-sources/tests/fixtures/pc-sensors.json", import.meta.url);

/** The same two themes as version 1 has, whole, as themes of the user's own. */
const PACKAGES = "crates/sidegrid-formats/tests/fixtures/packages";
const THEMES = ["anime", "cyberspec"];

/** Numbers that are the same in each run, from a seed. */
function seeded(seed) {
  let at = seed;
  return () => {
    at = (at * 48_271) % 2_147_483_647;
    return at / 2_147_483_647;
  };
}

/** Every number goes up and down by a tenth of itself, each at its own pace, a step for each time it is asked for. */
export function moving() {
  const { sensors } = JSON.parse(readFileSync(FIXTURE, "utf8"));
  // As many cores as version 1's page shows.
  for (let core = 5; core <= 32; core++)
    sensors[`libre.acme_core_8_cpu_core__${core}`] = {
      value: 20 + core,
      unit: "%",
      name: `Acme Core 8 CPU Core #${core}`,
    };
  const random = seeded(1);
  const all = Object.entries(sensors).map(([name, sensor]) => [name, sensor, random() * 6, 5 + random() * 25]);
  let step = 0;
  return () => {
    step++;
    const now = ({ value, ...rest }, from, pace) =>
      typeof value === "number" ? { ...rest, value: value * (1 + 0.1 * Math.sin(from + (6.283 * step) / pace)) } : rest;
    return Object.fromEntries(all.map(([name, sensor, from, pace]) => [name, now(sensor, from, pace)]));
  };
}

const card = (id, widget, at, value) => ({
  id,
  widget: `sidegrid/${widget}`,
  at,
  ...(value && { settings: { value } }),
});
/** As near to the heavy page of 1.x as there are elements for. */
export const HEAVY = [
  card("glance", "glance", [0, 0, 12, 1]),
  card("system", "system", [0, 1, 6, 3]),
  card("cores", "cores", [6, 1, 3, 3]),
  card("history", "history", [9, 1, 3, 3]),
  card("cpu", "cpu", [0, 4, 3, 2]),
  card("drives", "drives", [3, 4, 3, 2]),
  card("traffic", "traffic", [6, 4, 3, 2]),
  card("clock", "value", [9, 4, 2, 2], "now"),
  card("memory", "value", [11, 4, 1, 2], "mem.load"),
];
/** What is around it on every page: a rail with two values, and an island that shows them, as version 1's does. */
export const AROUND = {
  pinned: [
    {
      id: "rail",
      edge: "left",
      size: 72,
      rail: [
        { pages: true },
        { space: true },
        { id: "rail-cpu", widget: "sidegrid/value", settings: { value: "cpu.load" } },
        { id: "rail-gpu", widget: "sidegrid/value", settings: { value: "gpu.load" } },
      ],
    },
  ],
  island: { idle: ["values"], values: [{ value: "cpu.load" }, { value: "gpu.load" }] },
};
const LIGHT = [
  card("clock", "value", [0, 0, 6, 6], "now"),
  card("cpu", "value", [6, 0, 6, 3], "cpu.load"),
  card("graphics", "value", [6, 3, 6, 3], "gpu.load"),
];
const screenOf = (title, cards, around) => ({
  format: 1,
  title,
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 6, gap: 8, pad: 8 },
  theme: `mine/${THEMES[0]}`,
  ...around,
  pages: [
    { id: "cards", title, cards },
    { id: "empty", title: "Empty", cards: [] },
  ],
});

/** Starts it, with a display for each page. */
export async function startNow(browser) {
  const pc = await madeUpPc(moving());
  for (const name of THEMES)
    cpSync(join(PACKAGES, `f3nn3x.${name}/themes/${name}`), join(pc.server.folder, "mine/themes", name), {
      recursive: true,
    });
  await pc.start();
  const saved = new Map();
  /** Saves a screen, as the studio does. */
  const save = async (name, screen) => {
    const before = saved.has(name) ? { "if-match": saved.get(name) } : { "if-none-match": "*" };
    const answer = await pc.ask("PUT", `api/files/screens/${name}`, screen, before);
    saved.set(name, answer.headers.get("etag"));
  };
  const letIn = async (name) => {
    const { context, page } = await opened(browser, pc.server.display(), { first: "h1" });
    await pc.letIn(await page.locator("h1").textContent(), name, `mine/${name}`);
    await page.waitForURL(/#/);
    const address = page.url();
    await context.close();
    return address;
  };
  const screens = { heavy: screenOf("Heavy", HEAVY, AROUND), light: screenOf("Light", LIGHT) };
  for (const [name, screen] of Object.entries(screens)) await save(name, screen);
  const addresses = { heavy: await letIn("heavy"), light: await letIn("light") };
  /** On these pages, or on both. */
  const wear = async (theme, names = Object.keys(screens)) => {
    for (const [name, screen] of Object.entries(screens).filter(([name]) => names.includes(name)))
      await save(name, { ...screen, theme: `mine/${theme}` });
  };
  /** Each has an accent of its own. */
  const accents = Object.fromEntries(
    THEMES.map((name) => {
      const file = join(PACKAGES, `f3nn3x.${name}/themes/${name}/theme.json`);
      return [name, JSON.parse(readFileSync(file, "utf8")).colors.accent.toLowerCase()];
    }),
  );
  /**
   * All cards wear it, in their sizes and its fonts. Asking for styles all the time would make the change itself longer, so it only looks
   * when the page says that it has found sizes: that is the last thing it does before it draws.
   */
  const worn = (page, theme) =>
    page.evaluate(
      (accent) =>
        new Promise((done) => {
          const host = document.querySelector(".host");
          const isWorn = () => {
            const cards = [...host.shadowRoot.querySelectorAll(".card")];
            const has = (one) => getComputedStyle(one).getPropertyValue("--own-accent").trim().toLowerCase() === accent;
            const isLoading = [...document.fonts].some((one) => one.status === "loading");
            return (
              cards.length > 0 &&
              has(cards[0]) &&
              !isLoading &&
              cards.every((one) => one.querySelector(".body[data-fitted]"))
            );
          };
          const look = () => {
            if (!isWorn()) return;
            observer.disconnect();
            done();
          };
          const observer = new MutationObserver(look);
          observer.observe(host, { attributeFilter: ["data-fits"] });
          look();
        }),
      accents[theme],
    );
  /** How often sizes were found: nothing of a change is left when this stays the same. */
  const fits = (page) => page.locator(".host").getAttribute("data-fits");
  return { addresses, first: FIRST, wear, worn, fits, save, letIn, screens, stop: pc.remove, pid: pc.server.pid };
}
