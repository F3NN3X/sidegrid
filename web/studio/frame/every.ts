import { useEffect, useSyncExternalStore } from "react";
import { onServer } from "../server.ts";
import { held } from "./held.ts";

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

/**
 * What is asked for once for the whole window, however many want to know. `begin` begins the looking when the first one does, and gives
 * what ends it after the last. They hear only what is another than before.
 */
export function watched<T>(begin: () => () => void) {
  const { get, set, listen: hear } = held<T | undefined>(undefined);
  let many = 0;
  /** Ends the looking. Undefined while nobody wants to know. */
  let end: (() => void) | undefined;
  const listen = (call: () => void) => {
    const stop = hear(call);
    many++;
    end ??= begin();
    return () => {
      stop();
      many--;
      if (many > 0) return;
      end?.();
      end = undefined;
    };
  };
  return {
    get,
    put(next: T | undefined) {
      if (JSON.stringify(next) !== JSON.stringify(get())) set(next);
    },
    use: () => useSyncExternalStore(listen, get),
  };
}

/** `everySeen` for a component. `look` is the same one each time, from useCallback. */
export function useEvery(milliseconds: number, look: () => unknown) {
  useEffect(() => everySeen(milliseconds, look), [milliseconds, look]);
}
