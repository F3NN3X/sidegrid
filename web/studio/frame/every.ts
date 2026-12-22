import { useEffect } from "react";
import { onServer } from "../server.ts";

/** Looks again and again, as soon as the server is there. `look` is the same one each time, from useCallback. */
export function useEvery(milliseconds: number, look: () => unknown) {
  useEffect(() => {
    let there = false;
    const stop = onServer(() => {
      there = true;
      look();
    });
    const timer = setInterval(() => there && look(), milliseconds);
    return () => {
      stop();
      clearInterval(timer);
    };
  }, [milliseconds, look]);
}
