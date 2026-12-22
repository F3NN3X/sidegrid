// What is typed in a file and isn't in it yet. It stays as long as the window is open, wherever the user goes, and nothing is ever put in its
// place but by the user, or by what was typed itself once the file has it.
import { useCallback, useSyncExternalStore } from "react";

export interface Typed {
  text: string;
  /** The file as it was when this was begun: what is typed is a change to that. */
  base: string;
  /** It was given to the file, and nobody knows yet whether it stays there. */
  sent?: { text: string; base: string };
}

const all = new Map<string, Typed>();
const listeners = new Set<() => void>();
const listen = (call: () => void) => {
  listeners.add(call);
  return () => listeners.delete(call);
};
function put(key: string, typed: Typed | undefined) {
  if (typed) all.set(key, typed);
  else all.delete(key);
  for (const call of listeners) call();
}

export const typedIn = (key: string): Typed | undefined => all.get(key);
/** Whether there is something that no file has and none was given. */
export const isTyped = (key: string) => {
  const typed = all.get(key);
  return typed !== undefined && typed.text !== typed.sent?.text;
};

/** Another one only when it begins, ends or is about another file: each key is only in its text. */
export const useTyped = (key: string) =>
  useSyncExternalStore(
    listen,
    useCallback(() => all.get(key), [key]),
  );

/** `now`: the file as it is here. */
export function type(key: string, text: string, now: string) {
  const typed = all.get(key);
  if (!typed) put(key, { text, base: now });
  // As it was, and nothing came between.
  else if (!typed.sent && text === typed.base && text === now) put(key, undefined);
  else typed.text = text;
}

/** The file was given this. What is typed from here on is a change to `now`, which has it. */
export function sent(key: string, text: string, now: string) {
  const typed = all.get(key);
  if (typed) put(key, { text: typed.text, base: now, sent: { text, base: typed.base } });
}

/** The file has been saved, or put back. `isIn`: with what was given. If not, that is only typed again. */
export function settle(key: string, isIn: boolean) {
  const typed = all.get(key);
  if (!typed?.sent) return;
  const { text, sent } = typed;
  if (!isIn) put(key, { text, base: sent.base });
  else put(key, text === sent.text ? undefined : { text, base: typed.base });
}

export const drop = (key: string) => put(key, undefined);
