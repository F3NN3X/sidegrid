// A drawing of the theme in the place of an element: which one it is, and what a value writes into it.

import { relight } from "../theme/blink";
import type { Drawing } from "../theme/drawing";
import { copyOf } from "../theme/drawing";
import { hasUnder, underOf } from "../theme/under";
import { mark, states } from "../write";

export class Drawn {
  readonly #node: Element;
  #drawing: Drawing | undefined;
  #copy: SVGSVGElement | undefined;

  constructor(node: Element) {
    this.#node = node;
  }

  /** Draws this one, or none. Whether it is another one. */
  wear(drawing: Drawing | undefined): boolean {
    if (drawing === this.#drawing) return false;
    this.#drawing = drawing;
    this.#copy = drawing && copyOf(drawing);
    this.#node.toggleAttribute("data-drawing", drawing !== undefined);
    if (this.#copy) underOf(this.#node)?.drawing.replaceChildren(this.#copy);
    else hasUnder(this.#node)?.drawing.replaceChildren();
    return true;
  }

  /** How far the value has come, from 0 to 1, and what it means. */
  show(share: number, ...words: (string | undefined)[]) {
    if (!this.#copy) return;
    this.#copy.style.setProperty("--share", share.toFixed(4));
    mark(this.#copy, "data-none", share === 0 ? "" : undefined);
    if (mark(this.#copy, "data-now", states(...words)) && this.#drawing?.blinks) relight();
  }
}
