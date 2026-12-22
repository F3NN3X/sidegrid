import { type MouseEvent, useRef, useState } from "react";
import type { Source } from "../source";

/**
 * What is told until somebody has seen it, and the key that says so. It says it of what stood there when the finger came down: another one
 * can have taken its place since. What can't be said to the server is only gone here, until that says again what there is.
 */
export function useSeen<T extends { id: string }>(told: T | undefined, source: Source) {
  const pressed = useRef<T>(undefined);
  const [gone, setGone] = useState<T>();
  const key = {
    onPointerDown: () => {
      pressed.current = told;
    },
    onClick: async ({ detail }: MouseEvent) => {
      // A key of a keyboard has no finger that came down.
      const one = detail === 0 ? told : pressed.current;
      pressed.current = undefined;
      if (one && !(await source.seen(one.id))) setGone(one);
    },
  };
  return [told === gone ? undefined : told, key] as const;
}
