import { useSyncExternalStore } from "react";
import { call } from "../app.ts";

/** What the app says of updates (desktop/src/updater.rs). */
export interface Update {
  /** False for a copy that somebody made themselves: it isn't updated. */
  installed: boolean;
  version: string;
  /** This version is a beta. */
  beta: boolean;
  doing: "nothing" | "looking" | "fetching" | "saving" | "leaving";
  /** When somebody last said which versions there are. */
  looked?: string | null;
  /** When it was tried last nobody answered, or nobody had a list of these versions. */
  silence?: "nobody" | "no-list" | null;
  /** Whose versions are looked for. */
  channel: "stable" | "beta";
  /** A newer version. `news` is text that came from outside. */
  found?: { version: string; news: string; ready: boolean; later: boolean } | null;
  /** It is installed as soon as it is here. */
  wanted: boolean;
  percent?: number | null;
  /** `without`: there can be no backup, and the user can go on without one. */
  wrong?: { during: Update["doing"]; say: string; without: boolean } | null;
  /** How the last update went, until somebody read it. */
  after?: { from: string; to: string; done: boolean; open?: boolean; why?: string | null } | null;
}

let state: Update | undefined;
const listeners = new Set<() => void>();

async function read() {
  state = ((await call("update_state")) as Update | undefined) ?? undefined;
  for (const tell of listeners) tell();
}

window.addEventListener("sidegrid-update", read);

function listen(tell: () => void) {
  if (listeners.size === 0) void read();
  listeners.add(tell);
  return () => listeners.delete(tell);
}

/** Undefined in a browser, and until the app has said it. */
export const useUpdate = () => useSyncExternalStore(listen, () => state);

export const lookForUpdate = () => call("update_look");
/** The app fetches it when it isn't here, makes a backup, saves every window, and goes. */
export const installUpdate = (version: string, withoutBackup = false) =>
  call("update_install", { version, withoutBackup });
export const later = () => call("update_later");
export const seen = () => call("update_seen");
