// What a widget says of how sound is shown: a number, a switch or a word, or the setting that holds it.
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";

type Read<T> = (look: Look) => T;

/** A number, held between the two that make sense. Undefined when it isn't said, or isn't known yet. */
export function numberOf(
  scope: Scope,
  given: number | string | undefined,
  low: number,
  high: number,
): Read<number | undefined> {
  const held = (value: unknown) =>
    typeof value === "number" && Number.isFinite(value) ? Math.min(Math.max(value, low), high) : undefined;
  if (typeof given !== "string") return () => held(given);
  const read = scope.raw(given);
  return (look) => held(read(look).value);
}

export function switchOf(scope: Scope, given: boolean | string | undefined): Read<boolean> {
  if (typeof given !== "string") return () => given === true;
  const read = scope.raw(given);
  return (look) => read(look).value === true;
}

/** One of these words. Undefined when it is none of them. */
export function wordOf<T extends string>(
  scope: Scope,
  given: string | undefined,
  words: readonly T[],
): Read<T | undefined> {
  const known = (value: unknown) => words.find((word) => word === value);
  if (given === undefined || known(given)) return () => known(given);
  const read = scope.raw(given);
  return (look) => known(read(look).value);
}

const less = typeof matchMedia === "undefined" ? undefined : matchMedia("(prefers-reduced-motion: reduce)");
/** Whether the user wants less movement: then a level is where it was read, and nothing moves in between. */
export const isCalm = () => less?.matches === true;
/** Tells each time that is another. Gives what ends it. */
export function onCalm(tell: () => void): () => void {
  less?.addEventListener("change", tell);
  return () => less?.removeEventListener("change", tell);
}
