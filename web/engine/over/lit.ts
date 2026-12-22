// The cards that light up for the alerts that are open: those an alert names, and those that show a value it is about.
import type { WireLit } from "../../formats/types";
import type { Names } from "../values/names";
import { mark } from "../write";

interface One {
  id: string;
  node: Element;
  names: Names;
}
/** The more serious one wins. */
const WORST = ["danger", "warning", "info"] as const;

export class Lit {
  readonly #cards = new Set<One>();
  #all: readonly WireLit[] = [];

  /** Takes a card, once all on it has read its values. Returns how to let it go. */
  take(id: string, node: Element, names: Names): () => void {
    const one = { id, node, names };
    this.#cards.add(one);
    this.#mark(one);
    return () => {
      this.#cards.delete(one);
      mark(node, "data-lit", undefined);
    };
  }

  show(all: readonly WireLit[]) {
    this.#all = all;
    for (const one of this.#cards) this.#mark(one);
  }

  #mark({ id, node, names }: One) {
    const mine = this.#all.filter(({ cards, values }) => cards?.includes(id) || values?.some(names.reads));
    mark(
      node,
      "data-lit",
      WORST.find((severity) => mine.some((one) => one.severity === severity)),
    );
  }
}
