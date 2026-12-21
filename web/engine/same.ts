// What the server sends is another object each time, also when it says the same. These give the one there was then, so that only what
// really changed is built again.
import { useMemo, useRef } from "react";

const isSame = (a: unknown, b: unknown) => a === b || JSON.stringify(a) === JSON.stringify(b);

export function useSame<T>(now: T): T {
  const last = useRef(now);
  if (!isSame(last.current, now)) last.current = now;
  return last.current;
}

/** Each by its name, and all of them when none is another. */
export function useSames<T>(make: () => Iterable<[string, T]>, of: unknown): ReadonlyMap<string, T> {
  const last = useRef<ReadonlyMap<string, T>>(new Map());
  // biome-ignore lint/correctness/useExhaustiveDependencies: `of` is all that `make` reads.
  return useMemo(() => {
    const before = last.current;
    const now = new Map<string, T>();
    for (const [name, one] of make()) {
      const old = before.get(name);
      now.set(name, old !== undefined && isSame(old, one) ? old : one);
    }
    const isAll = now.size === before.size && [...now].every(([name, one]) => before.get(name) === one);
    if (!isAll) last.current = now;
    return last.current;
  }, [of]);
}
