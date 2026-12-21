// What a page costs, as Chromium says it.

/** Time to settle, and the time that is measured, in ms. */
const [SETTLE, MEASURED] = [5000, 10_000];
/** How much slower the PC is made for a change of theme: a display's own PC is often a small one. */
const SLOWER = 4;
const VIEW = { width: 1920, height: 550 };

export const pause = (ms) => new Promise((done) => setTimeout(done, ms));
export const frames = (page) =>
  page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
export const middle = (all) => [...all].sort((a, b) => a - b)[all.length >> 1];

/** Notes when what `selector` finds is there for the first time, and how many clocks the page has running. */
const probe = (selector) => {
  const look = () => {
    if (window.firstAt !== undefined || !document.querySelector(selector)) return;
    window.firstAt = performance.now();
    observer.disconnect();
  };
  const observer = new MutationObserver(look);
  observer.observe(document, { childList: true, subtree: true, attributes: true, attributeFilter: ["data-fits"] });
  const clocks = new Set();
  window.clocks = () => clocks.size;
  const { setInterval: every, clearInterval: stop } = window;
  window.setInterval = (...asked) => {
    const id = every.apply(window, asked);
    clocks.add(id);
    return id;
  };
  window.clearInterval = (id) => {
    clocks.delete(id);
    stop.call(window, id);
  };
};

/**
 * Opens a page by itself, with what is counted of it. `first` is what stands for its first widget, and `sensors` where it reads them when
 * that isn't its own server.
 */
export async function opened(browser, address, { first, sensors }) {
  const context = await browser.newContext({ viewport: VIEW });
  const own = [new URL(address).origin, sensors];
  // Neither page is to reach another server: what runs on this PC is the owner's.
  await context.route(
    (url) => !own.includes(url.origin),
    (route) => route.abort(),
  );
  await context.addInitScript(probe, first);
  const page = await context.newPage();
  const devtools = await context.newCDPSession(page);
  await devtools.send("Performance.enable");
  await devtools.send("Network.enable");
  const scripts = new Set();
  const load = { requests: 0, script: 0 };
  devtools.on("Network.requestWillBeSent", () => load.requests++);
  devtools.on("Network.responseReceived", ({ type, requestId }) => type === "Script" && scripts.add(requestId));
  devtools.on("Network.loadingFinished", ({ requestId, encodedDataLength }) => {
    if (scripts.has(requestId)) load.script += encodedDataLength;
  });
  await page.goto(address);
  await page.locator(first).first().waitFor({ timeout: 30_000 });
  const metrics = async () => {
    const { metrics } = await devtools.send("Performance.getMetrics");
    return Object.fromEntries(metrics.map(({ name, value }) => [name, value]));
  };
  return { context, page, devtools, load, metrics };
}

/** What a page costs while nobody touches it. */
export async function idle(browser, address, from) {
  const { context, page, load, metrics } = await opened(browser, address, from);
  await pause(SETTLE);
  const before = await metrics();
  await pause(MEASURED);
  const after = await metrics();
  const firstAt = await page.evaluate(() => window.firstAt);
  await context.close();
  const each = (name) => (after[name] - before[name]) / (MEASURED / 1000);
  return {
    "work, ms a second": each("TaskDuration") * 1000,
    "of it script": each("ScriptDuration") * 1000,
    "layouts a second": each("LayoutCount"),
    "memory, MB": after.JSHeapUsedSize / 1024 / 1024,
    requests: load.requests,
    "scripts, KB": load.script / 1024,
    "first widget, ms": firstAt,
  };
}

/** How long it takes from asking for another theme until it is drawn. `wear` asks for the first or the second, `worn` waits for it. */
export async function themes(browser, address, { theme: { wear, worn }, ...from }, times) {
  const { context, page, devtools } = await opened(browser, address, from);
  await pause(3000);
  await devtools.send("Emulation.setCPUThrottlingRate", { rate: SLOWER });
  const took = [];
  for (let i = 1; i <= times; i++) {
    const start = performance.now();
    await wear(i % 2);
    await worn(page, i % 2);
    await frames(page);
    took.push(performance.now() - start);
    await pause(1000);
  }
  await context.close();
  return { "theme change, ms": middle(took), "at most": Math.max(...took) };
}

export const middles = (runs) =>
  Object.fromEntries(Object.keys(runs[0]).map((name) => [name, middle(runs.map((run) => run[name]))]));
