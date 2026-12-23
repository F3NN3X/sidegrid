import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { nightly } from "./nightly.ts";

const at = (day: number, hour: number, minute = 0) => new Date(2026, 0, day, hour, minute).getTime();
const HOUR = 3_600_000;

beforeEach(() => vi.useFakeTimers({ now: at(1, 20) }));
afterEach(() => vi.useRealTimers());

/** A page that was loaded at eight in the evening, and how often it loaded again. */
function page() {
  const all = { isThere: true, touched: 0, loads: 0 };
  let stop = () => {};
  const load = () => {
    stop();
    stop = nightly({
      loaded: Date.now(),
      touched: () => all.touched,
      isThere: async () => all.isThere || Promise.reject(new Error("nobody answers")),
      reload: () => {
        all.loads++;
        load();
      },
    });
  };
  load();
  return all;
}

test("a page loads again once a night, and never while the server is gone", async () => {
  const one = page();
  await vi.advanceTimersByTimeAsync(7 * HOUR);
  expect(one.loads).toBe(0);
  await vi.advanceTimersByTimeAsync(20 * HOUR);
  expect(one.loads).toBe(1);

  one.isThere = false;
  await vi.advanceTimersByTimeAsync(24 * HOUR);
  expect(one.loads).toBe(1);

  // It is back in the middle of the next night, and somebody is there.
  await vi.advanceTimersByTimeAsync(at(4, 4, 30) - Date.now());
  one.isThere = true;
  one.touched = Date.now();
  await vi.advanceTimersByTimeAsync(9 * 60_000);
  expect(one.loads).toBe(1);
  await vi.advanceTimersByTimeAsync(2 * 60_000);
  expect(one.loads).toBe(2);
});
