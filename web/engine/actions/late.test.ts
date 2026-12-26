import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { Scope } from "../scope";
import { rememberIn } from "./late";
import { fill } from "./run";

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

/** A card that pages: `next.<n>` is what comes after n, once it is here. */
function pages() {
  const known: Record<string, unknown> = { "next.0": 1 };
  let page: unknown = 0;
  const readers = new Set<() => void>();
  const whole = (name: string) => () => name.replace("{my.page}", String(page));
  const get = (name: string) => known[whole(name)()];
  const memory = {};
  const scopeOf = () =>
    ({
      memory,
      raw: (name: string) => () => ({ value: get(name) ?? undefined }),
      now: (read: () => unknown) => read(),
      names: { whole, isSaid: (name: string) => get(name) !== undefined },
      add: (run: () => void) => {
        readers.add(run);
        run();
        return () => readers.delete(run);
      },
    }) as unknown as Scope;
  const scope = scopeOf();
  const comes = async (all: Record<string, unknown>) => {
    Object.assign(known, all);
    for (const run of [...readers]) run();
    await vi.advanceTimersByTimeAsync(0);
  };
  const to = (word: string | number, mayWait = true, on = scope) => {
    const remember = (words: Record<string, string | number | boolean>) => {
      const now = fill(words.page, on);
      if (now !== undefined) page = now;
      return now !== undefined;
    };
    return rememberIn({ words: { page: word }, scope: on, remember }, mayWait);
  };
  return { comes, to, next: () => to("{next.{my.page}}"), page: () => page, scopeOf };
}

it("counts each touch, also before what it asks for has come", async () => {
  const { comes, next, to, page } = pages();
  expect([next(), next(), next(), page()]).toEqual([true, true, true, 1]);
  await comes({ "next.1": 2 });
  expect(page()).toBe(2);
  // One that needs nothing waits for its turn too.
  to(0);
  expect(page()).toBe(2);
  await comes({ "next.2": 3 });
  expect(page()).toBe(0);
});

it("says at once that something isn't known when nothing is on its way", async () => {
  const { comes, next, page } = pages();
  expect(next()).toBe(true);
  // There is none after this one.
  await comes({ "next.1": null });
  expect([next(), page()]).toEqual([false, 1]);
  await comes({ "next.1": undefined });
  await vi.advanceTimersByTimeAsync(3000);
  expect(next()).toBe(false);
});

it("keeps the touches on all rows of a card in one line", async () => {
  const { comes, next, to, page, scopeOf } = pages();
  next();
  next();
  to(7, true, scopeOf());
  await comes({ "next.1": 2 });
  expect(page()).toBe(7);
});

it("doesn't wait when something else comes after it, and is newer than what waits", async () => {
  const { comes, next, to, page } = pages();
  next();
  expect(to("{next.{my.page}}", false)).toBe(false);
  next();
  expect(to(7, false)).toBe(true);
  await comes({ "next.1": 2 });
  expect(page()).toBe(7);
});

it("doesn't wait for ever", async () => {
  const { comes, next, page } = pages();
  next();
  next();
  await vi.advanceTimersByTimeAsync(3000);
  await comes({ "next.1": 2 });
  expect(page()).toBe(1);
  expect(next()).toBe(true);
  expect(page()).toBe(2);
});
