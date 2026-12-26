// Cells for a meter or a fader: pictures of one cell, repeated along its bars by the browser. A level only says up to which one they are seen.
import type { Palette } from "../../theme/colors";
import type { Drawing } from "../../theme/drawing";
import { cellPicture } from "./cells";

/** The fewest cells there are, and how narrow and how wide one is, in px, when nobody says how many. */
const [FEWEST, NARROW, WIDE] = [5, 6, 14];
/** What a cell is lit for, by the role of its colour. */
const LIT: Record<string, string[]> = {
  lit: ["lit", "normal"],
  warning: ["lit", "warning"],
  danger: ["lit", "danger"],
};

export class Segments {
  readonly #node: HTMLElement;
  readonly #isUpright: boolean;
  readonly #sizes: ResizeObserver;
  readonly #bar: HTMLElement;
  #worn: unknown[] = [];
  #drawing: Drawing | undefined;
  #wanted: number | undefined;
  #size = { width: 0, height: 0 };
  /** How many there are. 0: it isn't made of cells. */
  count = 0;

  /** `changed` is called when there are more of them, or fewer. */
  constructor(node: HTMLElement, bar: HTMLElement, isUpright: boolean, changed: () => void) {
    [this.#node, this.#bar, this.#isUpright] = [node, bar, isUpright];
    this.#sizes = new ResizeObserver(([{ contentRect }]) => {
      this.#size = contentRect;
      if (this.#lay()) changed();
    });
  }

  /** Made of this cell, or of none. */
  wear(drawing: Drawing | undefined, palette: Palette, wanted: number | undefined) {
    const now = [drawing, palette, wanted];
    if (now.every((one, i) => one === this.#worn[i])) return;
    if (!drawing) this.#sizes.disconnect();
    else if (!this.#drawing) this.#sizes.observe(this.#bar);
    [this.#worn, this.#drawing, this.#wanted] = [now, drawing, wanted];
    if (drawing) {
      const put = (name: string, words: string[], level?: string) =>
        this.#node.style.setProperty(`--cell-${name}`, cellPicture(drawing, palette, words, this.#isUpright, level));
      put("off", ["unlit"]);
      for (const [role, words] of Object.entries(LIT)) put(role, words, role);
    }
    this.#lay();
  }

  #lay(): boolean {
    const had = this.count;
    const { width, height } = this.#size;
    const [long, high] = this.#isUpright ? [height, width] : [width, height];
    if (!this.#drawing) this.count = 0;
    else {
      const each = Math.min(Math.max((high * this.#drawing.width) / this.#drawing.height, NARROW), WIDE);
      this.count = this.#wanted ?? Math.max(Math.floor(long / each), FEWEST);
    }
    this.#node.style.setProperty("--count", String(this.count));
    return this.count !== had;
  }

  /** Where the last cell ends that is lit so far. */
  snap = (share: number) => (this.count > 0 ? Math.round(share * this.count) / this.count : share);

  close() {
    this.#sizes.disconnect();
  }
}
