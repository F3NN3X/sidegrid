import { useSyncExternalStore } from "react";
import { forget, leave } from "./unsaved.tsx";

/** Where the user is: `#sources/values` is the section `sources`, and in it `values`. */
export interface Address {
  section: string;
  /** What comes after the section, for the section itself. */
  rest: string[];
}

let written = location.hash;
/** Where that is among what the back button goes through. */
let entry = navigation.currentEntry?.key;
let address = read();
const followers = new Set<() => void>();

function read(): Address {
  const [section = "", ...rest] = written.slice(1).split("/").map(plain);
  return { section, rest };
}

function plain(part: string): string {
  try {
    return decodeURIComponent(part);
  } catch {
    return part;
  }
}

function follow() {
  written = location.hash;
  entry = navigation.currentEntry?.key;
  address = read();
  for (const call of followers) call();
}

/** The browser is there already. The studio stays where it is until the user has said that what is typed can go. */
window.addEventListener("hashchange", () => {
  if (location.hash === written) forget();
  else leave(follow, { stay: () => entry && navigation.traverseTo(entry) });
});

const listen = (call: () => void) => {
  followers.add(call);
  return () => followers.delete(call);
};

export const useAddress = () => useSyncExternalStore(listen, () => address);

const hashOf = (parts: string[]) => `#${parts.map(encodeURIComponent).join("/")}`;

/** Goes to a section, or to something in it. The mouse's back button leads back. */
export function go(...parts: [section: string, ...rest: string[]]) {
  const to = hashOf(parts);
  // There already: nothing goes away.
  if (to === written) return;
  leave(() => {
    location.hash = to;
  });
}

/** An address that names no section there is becomes that of this one. */
export function begin(section: string) {
  history.replaceState(null, "", hashOf([section]));
  follow();
}

/**
 * Puts right what a section's own address has after its name. Not when the user is on the way to another one: a section stays where it
 * was until the next one is there, and would call them back.
 */
export function replace(...parts: [section: string, ...rest: string[]]) {
  if (location.hash !== written || address.section !== parts[0]) return;
  history.replaceState(null, "", hashOf(parts));
  follow();
}
