import { held } from "./held.ts";

// What the app knows of a server that isn't there (desktop/src/server.rs), such as who has its port.
const wrong = held<string | undefined>(undefined);

window.addEventListener("sidegrid-wrong", (event) => {
  const { detail } = event as CustomEvent<string | undefined>;
  wrong.set(detail && `${detail.charAt(0).toUpperCase()}${detail.slice(1)}`);
});

/** Undefined: nothing, or nobody knows. */
export const useWrong = wrong.use;
