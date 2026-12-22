// What a page costs, as Chromium says it.

/** Time to settle, and to get used to another speed, in ms. */
const [SETTLE, CHANGED] = [5000, 2000];
/** As fast as this PC is, and that many times slower: a display's own PC is often a small one. */
export const SPEEDS = [1, 4];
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

/** Milliseconds of work a second in the threads with this name, from a trace. */
export async function traced(browser, page, name, ms) {
  await browser.startTracing(page, { categories: ["__metadata", "disabled-by-default-devtools.timeline"] });
  await pause(ms);
  const { traceEvents: all } = JSON.parse(String(await browser.stopTracing()));
  const threads = new Set(
    all
      .filter((one) => one.name === "thread_name" && one.args.name.includes(name))
      .map((one) => `${one.pid} ${one.tid}`),
  );
  // By this name alone: the browser writes each task down under another one too.
  const tasks = all.filter((one) => one.ph === "X" && one.name === "RunTask" && threads.has(`${one.pid} ${one.tid}`));
  return tasks.reduce((sum, { dur = 0 }) => sum + dur, 0) / ms;
}

/** What a page costs while nobody touches it, at each speed. `picture` is where it is saved how the page looked. */
export async function idle(browser, address, from, theme, { seconds, picture }) {
  const { context, page, devtools, load, metrics } = await opened(browser, address, from);
  await from.worn(page, theme);
  await pause(SETTLE);
  const all = [];
  for (const rate of SPEEDS) {
    if (rate !== 1) {
      await devtools.send("Emulation.setCPUThrottlingRate", { rate });
      await pause(CHANGED);
    }
    const before = await metrics();
    await pause(seconds * 1000);
    const after = await metrics();
    const each = (name) => (after[name] - before[name]) / seconds;
    all.push({
      "work, ms a second": each("TaskDuration") * 1000,
      "of it script": each("ScriptDuration") * 1000,
      "of it styles": each("RecalcStyleDuration") * 1000,
      "layouts a second": each("LayoutCount"),
      ...(rate === 1 && {
        "memory, MB": after.JSHeapUsedSize / 1024 / 1024,
        requests: load.requests,
        "scripts, KB": load.script / 1024,
        "first widget, ms": await page.evaluate(() => window.firstAt),
      }),
    });
  }
  await devtools.send("Emulation.setCPUThrottlingRate", { rate: 1 });
  await page.screenshot({ path: picture });
  await context.close();
  return all;
}

/** How long it takes from asking for the other of two themes until it is drawn, at each speed. */
export async function themes(browser, address, { wear, worn, fits, ...from }, names, times) {
  const { context, page, devtools } = await opened(browser, address, from);
  await worn(page, names[0]);
  await pause(3000);
  const all = [];
  for (const rate of SPEEDS) {
    await devtools.send("Emulation.setCPUThrottlingRate", { rate });
    const took = Object.fromEntries(names.map((name) => [name, []]));
    for (let i = 1; i <= times * names.length; i++) {
      const theme = names[i % names.length];
      const start = performance.now();
      await wear(theme, ["heavy"]);
      await worn(page, theme);
      await frames(page);
      took[theme].push(performance.now() - start);
      const before = await fits?.(page);
      await pause(1000);
      if (before !== (await fits?.(page)))
        console.log(`After the end of the change to ${theme} sizes were found again.`);
    }
    all.push(
      Object.fromEntries(
        Object.entries(took).flatMap(([name, each]) => [
          [`to ${name}, ms`, middle(each)],
          [`to ${name}, at most`, Math.max(...each)],
        ]),
      ),
    );
  }
  await context.close();
  return all;
}

export const middles = (runs) =>
  Object.fromEntries(Object.keys(runs[0]).map((name) => [name, middle(runs.map((run) => run[name]))]));
