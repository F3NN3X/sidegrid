// The lowest, the mean and the highest of a value over the last day, for cpu.load@max: asked for, and then kept up with what is read.
import type { WireHistory } from "../../formats/types";
import type { Source } from "../source";
import type { Look } from "./readers";

export type Which = "min" | "mean" | "max";
export const isWhich = (word: string | undefined): word is Which => word === "min" || word === "mean" || word === "max";

/** Minutes they are of. */
const SPAN = 1440;
/** Milliseconds until they are asked for again, and until that when it failed. */
const [AGAIN, SOON] = [300_000, 30_000];
/** The same for a time above a limit, which is told in minutes. */
const EACH = 60_000;

interface One {
  /** What the server said, and what was read since. Nothing in it: the server has no readings yet. */
  kept?: Partial<Pick<WireHistory, Which>>;
  again: number;
}

/** What several cards read of the same value is asked for once. */
export class Stats {
  readonly #ask: Source["history"];
  readonly #changed: (key: string) => void;
  readonly #all = new Map<string, One>();
  readonly #above = new Map<string, { seconds?: number; again: number }>();

  /** `changed` is called with what readers of it wait for. */
  constructor(ask: Source["history"], changed: (key: string) => void) {
    this.#ask = ask;
    this.#changed = changed;
  }

  /** `now` is what is read of it now. */
  get(name: string, now: unknown, which: Which, look: Look): number | undefined {
    look.own(`stats ${name}`);
    let one = this.#all.get(name);
    if (!one) {
      // The rows of a list can come and go without end. What nobody has read for a whole round isn't kept.
      for (const [other, { again }] of this.#all) if (look.now() > again + AGAIN) this.#all.delete(other);
      one = { again: 0 };
      this.#all.set(name, one);
    }
    if (look.now() >= one.again) this.#question(name, one, look.now());
    const { kept } = one;
    if (!kept) return undefined;
    // What is read now can be lower or higher than all before, and then it stays that.
    if (typeof now === "number")
      for (const end of ["min", "max"] as const) kept[end] = Math[end](kept[end] ?? now, now);
    return kept[which] ?? undefined;
  }

  /** For how many seconds of the last day it was above this. Undefined while nobody has said. */
  above(name: string, limit: number, look: Look): number | undefined {
    const key = `above ${limit} ${name}`;
    look.own(key);
    let one = this.#above.get(key);
    if (!one) {
      for (const [other, { again }] of this.#above) if (look.now() > again + AGAIN) this.#above.delete(other);
      one = { again: 0 };
      this.#above.set(key, one);
    }
    if (look.now() >= one.again) {
      const asked = one;
      asked.again = look.now() + EACH;
      this.#ask(name, SPAN, limit).then(
        (kept) => {
          asked.seconds = kept?.above;
          this.#changed(key);
        },
        () => {},
      );
    }
    return one.seconds;
  }

  #question(name: string, one: One, at: number) {
    one.again = at + AGAIN;
    this.#ask(name, SPAN).then(
      (kept) => {
        one.kept = { min: kept?.min ?? one.kept?.min, mean: kept?.mean, max: kept?.max ?? one.kept?.max };
        this.#changed(`stats ${name}`);
      },
      () => {
        one.again = at + SOON;
      },
    );
  }
}
