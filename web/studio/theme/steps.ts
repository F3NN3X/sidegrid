import type { Change, Doc, How } from "../files/document.ts";

/** As a document has it: after so long without another one, the next is a step of its own. */
const APART = 1000;

/** One document, of any kind, as far as its order among others goes. */
type Turned = Pick<Doc<object>, "undo" | "redo" | "state">;

/**
 * What was done in Theme, in order. A theme's choice is in the screen and its changes are in a file of their own, and each has its own
 * steps: here is which of them comes next. One step can be in several files.
 */
export class Steps {
  #done: Turned[][] = [];
  #undone: Turned[][] = [];
  #count = 0;
  #last: { of?: unknown; as: string; at: number } = { as: "", at: 0 };

  change<T extends object>(doc: Doc<T>, change: Change<T>, how: How = {}): boolean {
    const [before, at, as] = [doc.state().doc, Date.now(), how.as ?? ""];
    const goesOn = as !== "" && this.#last.of === doc && this.#last.as === as && at - this.#last.at < APART;
    this.#last = { of: doc, as, at };
    if (!goesOn) this.#count += 1;
    // The document knows nothing of what was done elsewhere in between, so what is another step here has another name there.
    doc.change(change, { ...how, as: as && `${as} ${this.#count}` });
    if (doc.state().doc === before) return false;
    if (!goesOn) this.#add([doc as unknown as Turned]);
    return true;
  }

  /** The same change to several, as one step. Gives those it was done to, which is that step for `without`. */
  changeAll<T extends object>(docs: Doc<T>[], change: Change<T>): Doc<T>[] {
    this.#last = { as: "", at: 0 };
    const changed = docs.filter((doc) => {
      const before = doc.state().doc;
      doc.change(change);
      return doc.state().doc !== before;
    });
    if (changed.length > 0) this.#add(changed as unknown as Turned[]);
    return changed;
  }

  /** Takes the step back in these alone, unless all of it was taken back meanwhile. */
  without<T extends object>(step: Doc<T>[], docs: Doc<T>[]) {
    const at = this.#done.indexOf(step as unknown as Turned[]);
    if (at < 0) return;
    const [out, left] = [step.filter((doc) => docs.includes(doc)), step.filter((doc) => !docs.includes(doc))];
    for (const doc of out) doc.undo();
    this.#done.splice(at, 1, ...(left.length > 0 ? [left as unknown as Turned[]] : []));
  }

  #add(docs: Turned[]) {
    this.#done.push(docs);
    this.#undone = [];
  }

  /** `other`: what is left to undo in it was done here before Theme was opened this time. */
  can(to: "undo" | "redo", other?: Turned): boolean {
    if (to === "redo") return this.#undone.length > 0;
    return this.#done.length > 0 || other?.state().canUndo === true;
  }

  turn(to: "undo" | "redo", other?: Turned) {
    this.#last = { as: "", at: 0 };
    const [from, onto] = to === "undo" ? [this.#done, this.#undone] : [this.#undone, this.#done];
    const step = from.pop() ?? (to === "undo" && other?.state().canUndo ? [other] : undefined);
    if (!step) return;
    for (const doc of step) doc[to]();
    onto.push(step);
  }
}
