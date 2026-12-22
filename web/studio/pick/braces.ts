// Text with values in braces, such as "Hi {name}": whether its braces fit, as the server looks at them. Pure.
import { pieces } from "../../engine/values/names.ts";

/** The names in its braces. Undefined: the braces don't fit, or something else than a name is in them. */
export function namesIn(text: string): string[] | undefined {
  let depth = 0;
  for (const letter of text) {
    if (letter === "{") depth++;
    if (letter === "}" && --depth < 0) return undefined;
  }
  if (depth > 0) return undefined;
  const names = pieces(text).flatMap((piece) => {
    if (typeof piece === "string") return [];
    const both = piece.name.split(" of ");
    if (both.length === 2) return both;
    const [name, ...how] = piece.name.split(":");
    return how.length > 0 && how.join(":") === "" ? [""] : [name];
  });
  return names.every((name) => /^\S+$/.test(name)) ? names : undefined;
}

/** Whether it brings what a value is. */
export const isWhole = (text: unknown): text is string =>
  typeof text === "string" && text.includes("{") && namesIn(text) !== undefined;

/** Why the server would refuse this text, in a sentence. Undefined: it takes it. */
export function wrongIn(text: string, isThere: (name: string) => boolean): string | undefined {
  const names = namesIn(text);
  if (!names) return "Braces are for the name of a value, such as {clock.day}. This isn't used until they fit.";
  // Which one it is with a value in its name, nobody can tell before.
  const none = names.find((name) => !name.includes("{") && !isThere(name));
  return none === undefined ? undefined : `There is no value called “${none}”.`;
}
