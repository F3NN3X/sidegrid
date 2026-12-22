import { useSyncExternalStore } from "react";
import { leave } from "./unsaved.tsx";

/** Where the user is: `#sources/values` is the section `sources`, and in it `values`. */
export interface Address {
  section: string;
  /** What comes after the section, for the section itself. */
  rest: string[];
}

let written = location.hash;
/** Where that is among what the back button goes through. */
let entry = navigation.currentEntry?.key;
let now = read();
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
  now = read();
  for (const call of followers) call();
}

/** How often it was asked, and how the last question is taken back. */
let asked = 0;
let takeBack = () => {};

/** The browser is there already. The studio stays where it is until the user has said that what is typed can go. */
window.addEventListener("hashchange", () => {
  // The user is back where the question began.
  if (location.hash === written) return takeBack();
  asked += 1;
  const own = asked;
  // Asked again on the way further back, only the last one leads back.
  takeBack = leave(follow, { stay: () => own === asked && entry && navigation.traverseTo(entry) });
});

const listen = (call: () => void) => {
  followers.add(call);
  return () => followers.delete(call);
};

/** Where the user is now, for who asks once. */
export const address = () => now;

export const useAddress = () => useSyncExternalStore(listen, address);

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

/** The address becomes that of this section, and the back button knows nothing of it: also of one that named none there is. */
export function begin(section: string) {
  history.replaceState(null, "", hashOf([section]));
  follow();
}

/**
 * Puts right what a section's own address has after its name. Not when the user is on the way to another one: a section stays where it
 * was until the next one is there, and would call them back.
 */
export function replace(...parts: [section: string, ...rest: string[]]) {
  if (location.hash !== written || now.section !== parts[0]) return;
  history.replaceState(null, "", hashOf(parts));
  follow();
}
