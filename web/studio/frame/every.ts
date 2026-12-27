import { useEffect } from "react";
import { onServer } from "../server.ts";

/**
 * Looks again and again while somebody can see this window, and at once when it is seen again. Not while it is minimised or lies wholly
 * under other windows. Gives what ends it.
 */
export function whileSeen(milliseconds: number, look: () => unknown): () => void {
  const timer = setInterval(() => !document.hidden && look(), milliseconds);
  const turned = () => !document.hidden && look();
  document.addEventListener("visibilitychange", turned);
  return () => {
    clearInterval(timer);
    document.removeEventListener("visibilitychange", turned);
  };
}

/** The same as soon as the server is there. */
export function everySeen(milliseconds: number, look: () => unknown): () => void {
  let isThere = false;
  const stop = onServer(() => {
    isThere = true;
    look();
  });
  const end = whileSeen(milliseconds, () => isThere && look());
  return () => {
    stop();
    end();
  };
}

/** The same for a component. `look` is the same one each time, from useCallback. */
export function useEvery(milliseconds: number, look: () => unknown) {
  useEffect(() => everySeen(milliseconds, look), [milliseconds, look]);
}
