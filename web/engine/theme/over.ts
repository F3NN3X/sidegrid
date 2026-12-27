// What the text of a card stands on while a picture lies between the card and it, as colours.
import type { Scope } from "../scope";
import type { Look } from "../values/readers";
import { READ } from "./colors";

/** What a reader asks for that looks at it, to run again when it is another. */
const OVER = "over";
const cards = new WeakMap<object, string[]>();

/** Says it for all of a card. Undefined: there is no picture, or none that counts. */
export function putOver(scope: Scope, colors: string[] | undefined) {
  const card = scope.memory;
  if (cards.get(card)?.join() === colors?.join()) return;
  if (colors) cards.set(card, colors);
  else cards.delete(card);
  scope.changed([OVER]);
}

/** The same object as long as it is the same. */
export function overOf(scope: Scope, look: Look): string[] | undefined {
  look.own(OVER);
  return cards.get(scope.memory);
}

const NAMES = READ.flatMap((role) => [`--text-${role}`, `--shape-${role}`]);
/** The name a colour has on the body of such a card, until this rule has it count: a card in alarm keeps the colours of that. */
export const overName = (name: string) => name.replace("--", "--over-");
export const overRules = `[data-part="card"]:not([data-state~="warning"], [data-state~="danger"]) > .body[data-over] {
${NAMES.map((name) => `  ${name}: var(${overName(name)});`).join("\n")}
}`;
