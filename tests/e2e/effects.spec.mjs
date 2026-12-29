import { cpSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { madeUpPc } from "./made-up.mjs";

const FIXTURES = "crates/sidegrid-formats/tests/fixtures/packages";
/** Set to a folder to have pictures too. */
const { PICTURES } = process.env;

/** Everything a script would look for first. */
const WANTED =
  `fetch self window document WebSocket importScripts XMLHttpRequest Worker postMessage localStorage indexedDB
  performance Date setTimeout navigator location crypto OffscreenCanvas`.split(/\s+/);
const each = (inside) => `export default (fx) => fx.frame((t, dt, g) => { ${inside} });`;
/** What each of them does, and what is said of it. */
const BAD = {
  // It can be the PC that has no time, so it is tried again.
  Endless: [each("for (;;);"), "paused for 5 minutes: it is too slow"],
  Throws: [each("nothing.here;"), "was stopped: it failed: 'nothing' is not defined"],
  Hoards: [
    "export default (fx) => { const all = []; fx.frame(() => { for (;;) all.push([all.length, 1, 2, 3]); }); };",
    "was stopped: it takes too much memory",
  ],
  Nonsense: [
    each("g.rect(NaN, 'here', {}, null, { fill: 7, stroke: { stops: 'many' } }); g.path([1, 2, 3], {});"),
    "was stopped: it draws what isn't a drawing",
  ],
  Flashes: [
    each("if (Math.floor(t / 60) % 2) g.rect(0, 0, fx.size.w, fx.size.h, { fill: 'text' });"),
    "was stopped: it exceeded the flashing limit",
  ],
  // The language itself is busy with it, and asks nobody whether there is time.
  Deaf: [
    "const hay = 'a'.repeat(3e6), needle = 'a'.repeat(1e5) + 'b'; export default (fx) => fx.frame(() => hay.indexOf(needle));",
    "was stopped: it stopped responding",
  ],
};
const GOOD = each("g.rect(20, 20, 200, 60, { fill: 'accent' });");
/** What does harm where it isn't seen at once, and what is said of it: one of these. */
const HIDDEN = {
  // On a page that is dark itself. Over a light picture it is seen.
  Black: [
    "export default (fx) => { let n = 0; fx.frame((t, dt, g) => n++ % 2 && g.rect(0, 0, fx.size.w, fx.size.h, { fill: '#000000' })); };",
    "was stopped: it exceeded the flashing limit.",
  ],
  // Ten changes in a second, half of them on each side of the moment the page in little is moved, and then nothing until the next.
  Timed: [
    `export default (fx) => {
      let moved = -Infinity;
      fx.frame((t, dt, g) => {
        if (t - moved >= 3000) moved = t;
        const near = Math.min(t - moved, 3000 - (t - moved));
        if (near < 450 && Math.floor(near / 90) % 2) g.rect(0, 0, fx.size.w, fx.size.h, { fill: "text" });
      });
    };`,
    "was stopped: it exceeded the flashing limit.",
  ],
  // Good at first.
  Late: [
    "const hay = 'a'.repeat(3e6), needle = 'a'.repeat(1e5) + 'b'; export default (fx) => fx.frame((t) => t > 2000 && hay.indexOf(needle));",
    "was stopped: it stopped responding.",
  ],
  // Busy in every third frame, for about as long on any PC: more than its share, and far from the half second that is no answer. A PC that
  // has much else to do takes several times as long for it, and then it can be no answer after all: either way it is off.
  Third: [
    `const hay = "a".repeat(1e6);
    export default (fx) => {
      let [n, size] = [0, 60];
      fx.frame((t, dt) => {
        if (n % 3 === 1 && dt < 75) size *= 1.3;
        if (n++ % 3 === 0) hay.indexOf("a".repeat(size) + "b");
      });
    };`,
    "paused for 5 minutes: it used the most time when effects exceeded their limit.",
    "was stopped: it stopped responding.",
  ],
};
/** Says what it has found, and draws when that is nothing. */
const LOOKS = `
  const found = ${JSON.stringify(WANTED)}.filter((name) => name in globalThis);
  import("./good.js").then(() => { throw new Error("it was loaded"); });
  export default (fx) => {
    if (found.length > 0) throw new Error(found.join(" "));
    for (const one of [fx, fx.on]) try { one.rand = () => 0; } catch {}
    if (fx.rand() === 0) throw new Error("fx is another");
    fx.frame((t, dt, g) => {
      try { g.rect = 1; } catch {}
      g.rect(300, 20, 200, 60, { fill: "accent" });
    });
  };`;

const card = (id, widget, at) => ({ id, widget: `sidegrid/${widget}`, at });
const cards = [
  card("glance", "glance", [0, 0, 12, 1]),
  card("system", "system", [0, 1, 6, 3]),
  card("cores", "cores", [6, 1, 3, 3]),
  card("history", "history", [9, 1, 3, 3]),
  card("cpu", "cpu", [0, 4, 3, 2]),
  card("drives", "drives", [3, 4, 3, 2]),
  card("traffic", "traffic", [6, 4, 3, 2]),
];
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 6, gap: 8, pad: 8 },
  theme: "mine/cyberspec",
  pages: [{ id: "one", title: "One", cards }],
};

let pc;
let saved;
/** A theme of the user's own with these effects, by name. */
function theme(name, scripts) {
  const folder = join(pc.server.folder, "mine/themes", name);
  mkdirSync(join(folder, "effects"), { recursive: true });
  const own = Object.entries(scripts).map(([title, source]) => {
    const file = `${title.toLowerCase()}.js`;
    writeFileSync(join(folder, "effects", file), source);
    return { name: title, file, layer: "over" };
  });
  const colors = { screen: "#000000", card: "#111111", text: "#eeeeee", accent: "#5aa9ff" };
  writeFileSync(join(folder, "theme.json"), JSON.stringify({ format: 1, title: name, colors, effects: { own } }));
}

test.beforeAll(async () => {
  test.setTimeout(600_000);
  pc = await madeUpPc();
  const themes = join(pc.server.folder, "mine/themes");
  for (const name of ["anime", "cyberspec"])
    cpSync(join(FIXTURES, `f3nn3x.${name}/themes/${name}`), join(themes, name), { recursive: true });
  const bad = Object.fromEntries(Object.entries(BAD).map(([name, [source]]) => [name, source]));
  theme("bad", { Good: GOOD, ...bad });
  theme("looks", { Looks: LOOKS });
  for (const [name, [source]] of Object.entries(HIDDEN)) theme(name.toLowerCase(), { Good: GOOD, [name]: source });
  await pc.start();
});
test.afterAll(() => pc?.remove());

async function put(changed) {
  const etag = saved ? { "if-match": saved } : { "if-none-match": "*" };
  saved = (await pc.ask("PUT", "api/files/screens/desk", changed, etag)).headers.get("etag");
}
/** How many px of a layer have something on them. */
const drawn = (page, layer) =>
  page.evaluate((name) => {
    const canvas = document.querySelector(".host")?.shadowRoot.querySelector(`canvas[data-layer="${name}"]`);
    if (!canvas?.width) return 0;
    const copy = new OffscreenCanvas(canvas.width, canvas.height).getContext("2d");
    copy.drawImage(canvas, 0, 0);
    const { data } = copy.getImageData(0, 0, canvas.width, canvas.height);
    return data.filter((alpha, i) => i % 4 === 3 && alpha > 0).length;
  }, layer);
const canvases = (page) =>
  page.evaluate(() => document.querySelector(".host").shadowRoot.querySelectorAll("canvas").length);

test("effects are drawn shut in, one that does harm is stopped by name, and nothing is left of them", async ({
  page,
}) => {
  test.setTimeout(300_000);
  const said = [];
  page.on("console", (message) => said.push(message.text()));
  page.on("pageerror", (error) => said.push(`error: ${error.message}`));
  await page.setViewportSize(screen.size);
  await put(screen);
  await page.goto(pc.server.display());
  await pc.letIn(await page.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent(), "Tablet", "mine/desk");
  const picture = (name) => PICTURES && page.screenshot({ path: join(PICTURES, `${name}.png`) });
  const load = page.locator('[data-card="cpu"] .value:not(.room) [data-part="number"]').first();

  // Those of the two themes that have some.
  await expect.poll(() => drawn(page, "over")).toBeGreaterThan(1000);
  await picture("cyberspec");
  // The worker may load nothing, and only there may the sandbox run.
  const policy = async (address) => (await page.request.get(address)).headers()["content-security-policy"];
  expect(await policy(page.workers()[0].url())).toMatch(/default-src 'none'; connect-src 'none'.*'wasm-unsafe-eval'/);
  expect(await policy(pc.server.display())).not.toContain("wasm");
  await put({ ...screen, theme: "mine/anime" });
  await expect.poll(() => drawn(page, "behind")).toBeGreaterThan(100);
  await picture("anime");
  expect(said.filter((line) => /ffect "/.test(line))).toEqual([]);

  // What does harm, all at once: each is over, the values go on, and the good one is drawn.
  await put({ ...screen, theme: "mine/bad" });
  for (const [name, [, why]] of Object.entries(BAD))
    await expect
      .poll(() => said.filter((line) => line.startsWith("mine/bad: ") && line.includes(`ffect "${name}" `)), {
        timeout: 30_000,
      })
      .toEqual([`mine/bad: ${why.startsWith("was ") ? "The effect" : "Effect"} "${name}" ${why}.`]);
  pc.now.load = 63;
  await expect(load).toHaveText("63");
  await expect.poll(() => drawn(page, "over")).toBe(200 * 60);
  expect(said.filter((line) => /ffect "/.test(line))).toHaveLength(Object.keys(BAD).length);

  // What looks round finds nothing.
  await put({ ...screen, theme: "mine/looks" });
  await expect.poll(() => drawn(page, "over")).toBe(200 * 60);
  expect(said.filter((line) => /mine\/looks|^error|Content Security Policy|Refused/.test(line))).toEqual([]);

  // Without them, and with other themes a hundred times, no worker, canvas or listener is left.
  const wear = ["sidegrid/classic", "mine/anime", "mine/looks", "mine/cyberspec"];
  const change = async (i) => {
    await put({ ...screen, theme: wear[i % wear.length], title: `Desk ${i}` });
    const count = [0, 2, 1, 1][i % wear.length];
    await expect.poll(async () => [page.workers().length, await canvases(page)]).toEqual([Math.min(count, 1), count]);
  };
  const client = await page.context().newCDPSession(page);
  await client.send("Performance.enable");
  const count = async () => {
    await client.send("HeapProfiler.collectGarbage");
    const { metrics } = await client.send("Performance.getMetrics");
    return ["Nodes", "JSEventListeners"].map((name) => metrics.find((one) => one.name === name).value);
  };
  // What the last change left goes a moment later, and much later on a slow PC: it counts once it stands still.
  const left = async () => {
    const all = [];
    const isStill = async () => {
      all.push(String(await count()));
      return all.length > 3 && new Set(all.slice(-4)).size === 1;
    };
    await expect.poll(isStill, { intervals: [500], timeout: 60_000 }).toBe(true);
    return all.at(-1).split(",").map(Number);
  };
  for (let i = 0; i <= 8; i++) await change(i);
  const before = await left();
  // What isn't freed yet can be one theme more or less at either count. A leak is more each time, however often it is looked at.
  const isMore = (now) => now.some((count, i) => count > before[i]);
  let i = 9;
  for (; i <= 108; i++) await change(i);
  let after = await left();
  for (let more = 0; more < 3 && isMore(after); more++) {
    for (const end = i + 4; i < end; i++) await change(i);
    after = await left();
  }
  expect(isMore(after), `${before} and then ${after}`).toBe(false);
});

// One that draws its cards itself, and one whose cards only blur what is behind them.
for (const name of ["between", "blurred"])
  test(`${name}: an effect on the cards lies over what a theme draws on them, and under their text`, async ({
    page,
  }) => {
    const folder = join(pc.server.folder, "mine/themes", name);
    const drawnOn = JSON.parse(readFileSync(join(FIXTURES, "f3nn3x.cyberspec/themes/cyberspec/theme.json"), "utf8"));
    cpSync(join(FIXTURES, "f3nn3x.cyberspec/themes/cyberspec"), folder, { recursive: true });
    writeFileSync(join(folder, "effects/green.js"), each("g.rect(0, 0, fx.size.w, fx.size.h, { fill: '#00ff00' });"));
    const own = [{ name: "Green", file: "green.js", layer: "cards" }];
    const colors = { screen: "#203040", card: "#111111", text: "#eeeeee", accent: "#5aa9ff" };
    const glass = {
      format: 1,
      title: name,
      colors,
      styles: { card: { box: { fill: "card/60", glass: 12, corners: "round 20" } } },
    };
    const worn = name === "blurred" ? glass : drawnOn;
    writeFileSync(join(folder, "theme.json"), JSON.stringify({ ...worn, effects: { own } }));
    await page.setViewportSize(screen.size);
    await pc.ask("PUT", `api/files/screens/${name}`, { ...screen, theme: `mine/${name}` }, { "if-none-match": "*" });
    await page.goto(pc.server.display());
    await pc.letIn(await page.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent(), name, `mine/${name}`);
    await expect.poll(() => drawn(page, "cards")).toBeGreaterThan(1000);
    // The share of the middle of a card that is only the effect's green: all of it hides the text, none of it the effect.
    const green = async () => {
      const { x, y, width, height } = await page.locator('[data-card="cpu"]').boundingBox();
      const clip = { x: x + 20, y: y + 20, width: width - 40, height: height - 40 };
      const picture = (await page.screenshot({ clip })).toString("base64");
      return page.evaluate(async (base64) => {
        const bytes = Uint8Array.from(atob(base64), (letter) => letter.charCodeAt(0));
        const image = await createImageBitmap(new Blob([bytes]));
        const canvas = new OffscreenCanvas(image.width, image.height).getContext("2d");
        canvas.drawImage(image, 0, 0);
        const { data } = canvas.getImageData(0, 0, image.width, image.height);
        let count = 0;
        for (let i = 0; i < data.length; i += 4) count += data[i] < 5 && data[i + 1] > 250 && data[i + 2] < 5 ? 1 : 0;
        return count / (data.length / 4);
      }, picture);
    };
    await expect.poll(green).toBeGreaterThan(0.5);
    expect(await green()).toBeLessThan(0.97);
  });

for (const [name, [, ...whys]] of Object.entries(HIDDEN))
  test(`${name}: harm that is hidden is found too, and the other effect goes on`, async ({ page }) => {
    test.setTimeout(240_000);
    const [said, id] = [[], name.toLowerCase()];
    page.on("console", (message) => said.push(message.text()));
    await page.setViewportSize(screen.size);
    await pc.ask("PUT", `api/files/screens/${id}`, { ...screen, theme: `mine/${id}` }, { "if-none-match": "*" });
    await page.goto(pc.server.display());
    await pc.letIn(await page.getByRole("heading", { name: /^[A-Z]{6}$/ }).textContent(), name, `mine/${id}`);
    // It may be found only in the third worker, and each has ten seconds to begin.
    await expect
      .poll(() => said.filter((line) => line.startsWith(`mine/${id}: `)), { timeout: 120_000 })
      .toHaveLength(1);
    expect(
      whys.map((why) => `mine/${id}: ${why.startsWith("was ") ? "The effect" : "Effect"} "${name}" ${why}`),
    ).toContain(said.find((line) => line.startsWith(`mine/${id}: `)));
    await expect.poll(() => drawn(page, "over"), { timeout: 30_000 }).toBe(200 * 60);
  });
