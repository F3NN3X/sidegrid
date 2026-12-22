import { useSyncExternalStore } from "react";

// What the app knows of a server that isn't there (desktop/src/server.rs), such as who has its port.
let wrong: string | undefined;
const listeners = new Set<() => void>();
const listen = (call: () => void) => {
  listeners.add(call);
  return () => listeners.delete(call);
};

window.addEventListener("sidegrid-wrong", (event) => {
  const { detail } = event as CustomEvent<string | undefined>;
  wrong = detail && `${detail.charAt(0).toUpperCase()}${detail.slice(1)}`;
  for (const call of listeners) call();
});

/** Undefined: nothing, or nobody knows. */
export const useWrong = () => useSyncExternalStore(listen, () => wrong);
