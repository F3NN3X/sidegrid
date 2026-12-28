// Whether a word, or on and off, is the one that somebody said is well. Pure.
import type { Shown } from "../scope";

export const plain = (text: unknown) => String(text).trim().toLowerCase();

/** Whether this is what people call on, or off: true, Yes when it is written so, or on. */
export const says = (is: boolean, { map }: Shown["how"]["info"], word: string) =>
  [String(is), map?.[String(is)], is ? "on" : "off"].some((one) => plain(one) === word);

/** Undefined for a number, which has levels, and for what nobody knows. `word` is plain. */
export function isWell({ value, text, state, how }: Shown, word: string): boolean | undefined {
  if (state === "missing" || typeof value === "number") return undefined;
  if (typeof value === "boolean") return says(value, how.info, word);
  return [value, text].some((one) => plain(one) === word);
}
