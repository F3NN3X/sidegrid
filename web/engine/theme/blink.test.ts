import { afterEach, beforeEach, expect, it, vi } from "vitest";

/** Whether the page moves, by each thing that stops it. */
const page = { hidden: false, less: false, still: false, shown: true };
const heard: (() => void)[] = [];

beforeEach(() => {
  vi.resetModules();
  vi.useFakeTimers();
  const addEventListener = (_: string, again: () => void) => heard.push(again);
  vi.stubGlobal("document", {
    get hidden() {
      return page.hidden;
    },
    addEventListener,
  });
  vi.stubGlobal("matchMedia", () => ({
    get matches() {
      return page.less;
    },
    addEventListener,
  }));
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

/** As much of a node as the clock reads. */
function light(round: string, ahead = "") {
  const has = new Set<string>();
  const stage = { matches: () => page.still };
  const show = { getAttribute: () => "danger", parentElement: null };
  const now = { getAttribute: () => (page.shown ? "danger" : "normal") };
  const node = {
    isConnected: true,
    style: { getPropertyValue: (name: string) => (name === "--round" ? round : ahead) },
    closest: (what: string) => (what === ".stage" ? stage : what === "[data-show]" ? show : now),
    hasAttribute: (name: string) => has.has(name),
    toggleAttribute: (name: string, isOn: boolean) => (isOn ? has.add(name) : has.delete(name)),
    isDark: () => has.has("data-dark"),
  };
  return node as typeof node & SVGElement;
}

it("has no clock while nothing may move or nobody sees it, and goes on after that", async () => {
  const { blink, relight } = await import("./blink");
  const one = light("2.4s");
  blink([one]);
  await vi.advanceTimersByTimeAsync(0);
  expect(vi.getTimerCount()).toBe(1);
  const stops: [keyof typeof page, boolean][] = [
    ["hidden", true],
    ["less", true],
    ["still", true],
    ["shown", false],
  ];
  for (const [what, value] of stops) {
    page[what] = value;
    // The page's own two are heard by themselves.
    if (what === "hidden" || what === "less") for (const again of heard) again();
    else relight();
    await vi.advanceTimersByTimeAsync(0);
    expect(vi.getTimerCount(), what).toBe(0);
    page[what] = !value;
    if (what === "hidden" || what === "less") for (const again of heard) again();
    else relight();
    await vi.advanceTimersByTimeAsync(0);
    expect(vi.getTimerCount(), `${what}, and back`).toBe(1);
  }
  const seen = new Set<boolean>();
  for (let i = 0; i < 12; i++) {
    await vi.advanceTimersByTimeAsync(200);
    seen.add(one.isDark());
  }
  expect(seen.size).toBe(2);
});

it("lets no more than 200 blink on a page", async () => {
  const { blink } = await import("./blink");
  const all = Array.from({ length: 300 }, (_, i) => light("1s", String(i / 100)));
  blink(all);
  const dark = new Set<object>();
  for (let i = 0; i < 30; i++) {
    await vi.advanceTimersByTimeAsync(100);
    for (const one of all) if (one.isDark()) dark.add(one);
  }
  expect(dark.size).toBe(200);
});
