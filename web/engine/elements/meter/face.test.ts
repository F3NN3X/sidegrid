import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Drawn, type How } from "./face";

// The strip of colours is read back from a canvas, which only a browser has.
vi.mock("../spectrum/tones", () => ({ stepsOf: () => ["#000000", "#ffffff"], toneOf: () => "#000000" }));

/** A canvas that takes whatever is drawn on it. */
function canvas() {
  const context = new Proxy({} as Record<string, unknown>, {
    get: (all, name) => {
      if (name === "createLinearGradient") return () => ({ addColorStop: () => {} });
      return all[name as string] ?? (() => {});
    },
  });
  const style = { setProperty: () => {}, removeProperty: () => {} };
  return { getContext: () => context, style } as unknown as HTMLCanvasElement;
}

beforeEach(() => {
  vi.stubGlobal("window", { devicePixelRatio: 1 });
  vi.stubGlobal("document", { hidden: false });
  vi.stubGlobal("getComputedStyle", () => ({ color: "rgb(1, 2, 3)", fontFamily: "sans-serif" }));
});
afterEach(() => vi.unstubAllGlobals());

const how = (face: How["face"]): How => ({
  face,
  stops: [
    ["#000000", 0],
    ["#ffffff", 1],
  ],
  hasSides: false,
  isUpright: false,
  numbers: [],
  isCalm: false,
});
const shows = { levels: [0.6, 0.4] as [number, number] };

test("a needle swings by itself, and not while nobody can see it", () => {
  const drawn = new Drawn(canvas());
  drawn.size(200, 100);
  drawn.wear(how("needle"));
  expect(drawn.draw(1000, shows)).toBe(0);
  drawn.isAway = true;
  expect(drawn.draw(1016, shows)).toBeUndefined();
  drawn.isAway = false;
  expect(drawn.draw(1032, shows)).toBe(0);
});
