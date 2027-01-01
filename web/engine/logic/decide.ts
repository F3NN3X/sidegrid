// What a widget decides by conditions and then remembers, for my: the word of the first one that holds. Another word can have to last some
// seconds before it is taken, so that what comes and goes says nothing.
import type { Widget } from "../../formats/types";
import type { Names } from "../values/names";
import type { Look } from "../values/readers";
import { holds } from "./condition";
import { filled } from "./filled";

type Decision = NonNullable<Widget["decides"]>[string];
type Word = string | number | boolean | undefined;

/** The most seconds a word can have to last. */
const LONGEST = 60;
/** Milliseconds without a look after which nobody knows what held meanwhile, such as while the PC slept. */
const GAP = 5000;

export class Decisions {
  readonly #all: [id: string, one: Decision][];
  readonly #widget: Widget;
  readonly #names: Names;
  readonly #my: ReadonlyMap<string, unknown>;
  /** The word that is there instead of the one that was taken, and since when. */
  readonly #next = new Map<string, { word: Word; since: number; looked: number }>();
  /** The words that were taken from what is left of the last time: another one doesn't have to last. */
  readonly #guessed = new Set<string>();

  constructor(widget: Widget, names: Names, my: ReadonlyMap<string, unknown>) {
    this.#all = Object.entries(widget.decides ?? {});
    [this.#widget, this.#names, this.#my] = [widget, names, my];
  }

  get isEmpty(): boolean {
    return this.#all.length === 0;
  }

  /** The words that are taken now, by what they are remembered as. While one still has to last, who asks runs again each second. */
  look(look: Look): [id: string, word: NonNullable<Word>][] {
    return this.#all.flatMap(([id, one]): [string, NonNullable<Word>][] => {
      const start = this.#widget.my?.[id];
      const [had, word] = [this.#my.get(id), this.#wordOf(one, look) ?? start];
      const wasGuessed = this.#guessed.has(id);
      if (look.isKept?.()) this.#guessed.add(id);
      else this.#guessed.delete(id);
      if (word === undefined || word === had) {
        this.#next.delete(id);
        return [];
      }
      const lasts = this.#secondsOf(one, look);
      // From the start on nothing was said yet that could be kept.
      if (had !== start && lasts > 0 && !wasGuessed) {
        const [now, before] = [look.now(), this.#next.get(id)];
        // A clock that was put back, or a time that nobody looked, says nothing of how long it has lasted.
        const isSame = before?.word === word && now >= before.looked && now - before.looked <= GAP;
        const since = isSame ? before.since : now;
        this.#next.set(id, { word, since, looked: now });
        if (now - since < lasts * 1000) return [];
      }
      this.#next.delete(id);
      return [[id, word]];
    });
  }

  #get = (name: string, look: Look) => this.#names.get(this.#names.whole(name)(look), look);

  #wordOf({ first }: Decision, look: Look): Word {
    const get = (name: string) => this.#get(name, look);
    const fill = (text: string) => this.#names.whole(text)(look);
    return first.find((one) => one.if === undefined || holds(filled(one.if, fill, get), get))?.say;
  }

  #secondsOf({ lasts = 0 }: Decision, look: Look): number {
    const seconds = Number(typeof lasts === "string" ? this.#get(lasts, look) : lasts);
    return Math.min(Math.max(seconds || 0, 0), LONGEST);
  }
}
