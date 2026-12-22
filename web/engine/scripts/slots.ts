// The texts of what a script answered, apart from its shape. In the shape there is a mark in the place of each, which looks like a value to
// whatever draws it: so when the script says another text, only that is written.
import type { Look } from "../values/readers";

const MARK = "\u0000";
/** What stands in the place of the text with this number. No answer can have the same in it: every text of one becomes a mark. */
export const slot = (at: number) => `{${MARK}${at}}`;
const SLOT = new RegExp(`^\\{${MARK}(\\d+)\\}$`);
/** Which text a mark stands for. Undefined for one that is written as it is. */
export function slotted(text: string): number | undefined {
  const found = text.startsWith(`{${MARK}`) ? SLOT.exec(text)?.[1] : undefined;
  return found === undefined ? undefined : Number(found);
}

let last = 0;

export class Slots {
  readonly #key = `slots ${++last}`;
  #texts: string[];

  constructor(texts: string[]) {
    this.#texts = texts;
  }

  read(at: number, look: Look): string {
    look.own(this.#keyOf(at));
    return this.#texts[at] ?? "";
  }

  /** Takes others, as many as there were. Gives what readers of those that are others wait for. */
  put(texts: string[]): string[] {
    const before = this.#texts;
    this.#texts = texts;
    return texts.flatMap((text, i) => (text === before[i] ? [] : [this.#keyOf(i)]));
  }

  #keyOf = (at: number) => `${this.#key} ${at}`;
}
