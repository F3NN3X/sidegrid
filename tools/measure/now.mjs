// This version, with its own server on a folder of its own and sensors of a PC that never was.
import { readFileSync } from "node:fs";
import { madeUpPc } from "../../tests/e2e/made-up.mjs";
import { opened } from "./page.mjs";

/** The first size is found: there is a widget to see. */
export const FIRST = ".host[data-fits]";
const FIXTURE = new URL("../../crates/sidegrid-sources/tests/fixtures/pc-sensors.json", import.meta.url);

/** Numbers that are the same in each run, from a seed. */
function seeded(seed) {
  let at = seed;
  return () => {
    at = (at * 48_271) % 2_147_483_647;
    return at / 2_147_483_647;
  };
}

/** Every number goes up and down by a tenth of itself, each at its own pace, a step for each time it is asked for. */
function moving() {
  const { sensors } = JSON.parse(readFileSync(FIXTURE, "utf8"));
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
const HEAVY = [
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
const LIGHT = [
  card("clock", "value", [0, 0, 6, 6], "now"),
  card("cpu", "value", [6, 0, 6, 3], "cpu.load"),
  card("graphics", "value", [6, 3, 6, 3], "gpu.load"),
];
const screenOf = (title, cards) => ({
  format: 1,
  title,
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 6, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [
    { id: "cards", title, cards },
    { id: "empty", title: "Empty", cards: [] },
  ],
});

/** Starts it, with a display for each page. */
export async function startNow(browser) {
  const pc = await madeUpPc(moving());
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
  const screens = { heavy: screenOf("Heavy", HEAVY), light: screenOf("Light", LIGHT) };
  for (const [name, screen] of Object.entries(screens)) await save(name, screen);
  const addresses = { heavy: await letIn("heavy"), light: await letIn("light") };
  const wear = (which) =>
    save("heavy", {
      ...screens.heavy,
      theme: which ? { use: "sidegrid/classic", palette: "light" } : "sidegrid/classic",
    });
  /** The light one has white cards. */
  const worn = (page, which) =>
    page.waitForFunction(
      (isLight) => {
        const one = document.querySelector(".host").shadowRoot.querySelector(".card");
        return getComputedStyle(one).backgroundColor.includes("1 1 1") === isLight;
      },
      which === 1,
      { polling: 16 },
    );
  // Until another theme is drawn, this one can only change its palette, and version 1 changes everything.
  const only =
    "2.0 changes only the palette here, and 1.x its whole theme: not the same work until 2.0 draws another theme.";
  return { addresses, first: FIRST, theme: { wear, worn, only }, save, letIn, screens, stop: pc.remove };
}
