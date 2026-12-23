import { type MouseEvent, useCallback, useRef, useState } from "react";
import type { Source } from "../source";

/** What is told until it is said to be seen, and how to say that. What can't be said to the server is only gone here, until that says again what there is. */
export function useGone<T extends { id: string }>(told: T | undefined, source: Source) {
  const [gone, setGone] = useState<T>();
  const seen = useCallback(
    async (one: T) => {
      if (!(await source.seen(one.id))) setGone(one);
    },
    [source],
  );
  return [told === gone ? undefined : told, seen] as const;
}

/**
 * The same with a key that says so. It says it of what stood there when the finger came down: another one can have taken its place since.
 */
export function useSeen<T extends { id: string }>(told: T | undefined, source: Source) {
  const pressed = useRef<T>(undefined);
  const [now, seen] = useGone(told, source);
  const key = {
    onPointerDown: () => {
      pressed.current = told;
    },
    onClick: async ({ detail }: MouseEvent) => {
      // A key of a keyboard has no finger that came down.
      const one = detail === 0 ? told : pressed.current;
      pressed.current = undefined;
      if (one) await seen(one);
    },
  };
  return [now, key] as const;
}
