import { useSyncExternalStore } from "react";

/** Something that stays while the user is somewhere else in the window. Who listens hears each time it is set. */
export function held<T>(value: T) {
  let now = value;
  const listeners = new Set<() => void>();
  const listen = (call: () => void) => {
    listeners.add(call);
    return () => listeners.delete(call);
  };
  const get = () => now;
  return {
    get,
    listen,
    set(next: T) {
      now = next;
      for (const call of listeners) call();
    },
    use: () => useSyncExternalStore(listen, get),
  };
}
