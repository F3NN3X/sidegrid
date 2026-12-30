import type { Widget } from "../../formats/types.ts";
import type { Change, How } from "../files/document.ts";

const STEPS = 100;
/** After so long without another one, the next is a step of its own, as in a document. */
const APART = 1000;

interface Step {
  /** What it was before. */
  before: Widget;
  changes: readonly Change<Widget>[];
}

/**
 * Changes to a widget that isn't the user's: only here, until they make it their own. The changes are kept beside what comes of them, as
 * they are done again on the copy, in which the server has said whose values it reads.
 */
export class Draft {
  #now: Widget;
  #done: Step[] = [];
  #undone: Step[] = [];
  #last = { as: "", at: 0 };
  readonly #listeners = new Set<() => void>();

  constructor(from: Widget) {
    this.#now = from;
  }

  readonly now = () => this.#now;
  readonly listen = (call: () => void) => {
    this.#listeners.add(call);
    return () => this.#listeners.delete(call);
  };
  canUndo = () => this.#done.length > 0;
  canRedo = () => this.#undone.length > 0;
  /** Whether it has changes, also when none of them can be undone any more. */
  isChanged = () => this.#first.length > 0 || this.canUndo();

  change(change: Change<Widget>, { as = "" }: How = {}) {
    const [before, at] = [this.#now, Date.now()];
    const next = change(before);
    if (!next || JSON.stringify(next) === JSON.stringify(before)) return;
    const last = this.#done.at(-1);
    const goesOn = last && as !== "" && as === this.#last.as && at - this.#last.at < APART;
    this.#last = { as, at };
    if (goesOn) this.#done.splice(-1, 1, { before: last.before, changes: [...last.changes, change] });
    else this.#done.push({ before, changes: [change] });
    this.#undone = [];
    this.#put(next);
  }

  undo() {
    const step = this.#done.pop();
    if (!step) return;
    this.#undone.push(step);
    this.#last.as = "";
    this.#put(step.before);
  }

  redo() {
    const step = this.#undone.pop();
    if (!step) return;
    this.#done.push(step);
    this.#last.as = "";
    this.#put(all([step])(this.#now));
  }

  /** All of it as one change, for the copy. */
  whole = () => all([...this.#first, ...this.#done]);

  /** Those that can't be undone any more, and are in it all the same. */
  readonly #first: Step[] = [];

  #put(now: Widget) {
    if (this.#done.length > STEPS) this.#first.push(...this.#done.splice(0, this.#done.length - STEPS));
    this.#now = now;
    for (const call of this.#listeners) call();
  }
}

const all =
  (steps: readonly Step[]) =>
  (widget: Widget, onLost = () => {}): Widget =>
    steps
      .flatMap(({ changes }) => changes)
      .reduce((now, change) => {
        const next = change(now);
        // What it was for isn't there.
        if (!next) onLost();
        return next ?? now;
      }, widget);
