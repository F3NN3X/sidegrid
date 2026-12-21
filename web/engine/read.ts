// What a component draws from a value: how many rows there are, or whether something is there at all. Everything else is written into its
// nodes without React.
import { useLayoutEffect, useMemo, useState } from "react";
import type { Read, Scope } from "./scope";

/**
 * What is read now, and drawn again when it is another. It is known before anything is drawn, also when the card was built again: what
 * was read for the one before says nothing of this one. `read` is another function only when it reads something else.
 */
export function useRead<T>(scope: Scope, read: Read<T>, isSame: (a: T, b: T) => boolean = Object.is): T {
  const first = useMemo(() => ({ read, now: scope.now(read) }), [scope, read]);
  const [last, setLast] = useState(first);
  useLayoutEffect(() => {
    let had = first.now;
    return scope.add((look) => {
      const now = read(look);
      if (isSame(had, now)) return;
      had = now;
      setLast({ read, now });
    });
  }, [scope, read, first, isSame]);
  return last.read === read ? last.now : first.now;
}
