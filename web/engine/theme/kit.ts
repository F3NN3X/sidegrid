// The drawings and icons a page is drawn with: a theme's own, and where it has none, those that come with the page.
import type { CardLook } from "../../formats/types";
import { own } from "../own";
import { type Drawing, readDrawing } from "./drawing";
import gaugeHex from "./ready/gauge-hex.svg?raw";
import gaugeRing from "./ready/gauge-ring.svg?raw";
import type { Whole } from "./whole";

const files: Record<string, string> = import.meta.glob("../../../builtin/themes/classic/drawings/{art-*,bar}.svg", {
  eager: true,
  query: "?raw",
  import: "default",
});
/** Classic's, by their names. */
const CLASSIC = Object.fromEntries(
  Object.entries(files).map(([path, text]) => [path.replace(/^.*\/|\.svg$/g, ""), text]),
);
/** Gauges a theme only names. The usual one, arc, needs no drawing. */
const GAUGES: Record<string, string> = { ring: gaugeRing, hex: gaugeHex };
/** How thick those are, and as what their drawings have it. */
const THICK = 7;
const thickened = (drawing: string, by: number) =>
  drawing.replaceAll(`stroke-width="${THICK}"`, `stroke-width="${THICK * by}"`);

export class Kit {
  /** What isn't drawn as the theme has it, and why, in a sentence each. */
  readonly said: string[] = [];
  readonly #whole: Whole;
  readonly #own = new Map<string, Drawing>();
  readonly #icons = new Map<string, Drawing>();
  readonly #ready = new Map<string, Drawing | undefined>();

  constructor(whole: Whole) {
    this.#whole = whole;
    const { drawings, icons } = whole.files;
    const read = (all: Record<string, string>, into: Map<string, Drawing>, what: string) => {
      for (const [name, text] of Object.entries(all))
        try {
          into.set(name, readDrawing(text, whole.palette));
        } catch (error) {
          const why = error instanceof Error ? error.message : String(error);
          this.said.push(`The ${what} ${name} isn't drawn: ${why}.`);
        }
    };
    read(drawings, this.#own, "drawing");
    read(icons, this.#icons, "icon");
  }

  /** One of the theme's own, by its name. */
  own = (name: string): Drawing | undefined => this.#own.get(name);

  icon = (name: string): Drawing | undefined => this.#icons.get(name);

  /** For a kind of weather. Undefined when nobody has one. */
  art = (kind: string): Drawing | undefined => this.own(`art-${kind}`) ?? this.#from(CLASSIC, `art-${kind}`);

  /** For the bars, or undefined when they are only filled. `chosen` is what a card has for itself. */
  bar(chosen?: CardLook["bar"]): Drawing | undefined {
    if (chosen) return chosen === "cells" ? this.cells() : undefined;
    const found =
      this.own("bar") ?? (this.#whole.elements.bar?.style === "cells" ? this.#from(CLASSIC, "bar") : undefined);
    return found?.cell && found;
  }

  /** For what a widget wants made of cells, whatever the theme's bars are. */
  cells = (): Drawing | undefined => {
    const [mine, ready] = [this.own("bar"), this.#from(CLASSIC, "bar")];
    return mine?.cell ? mine : ready;
  };

  /**
   * For a gauge, or undefined for a plain ring. `number` says which it is on the page, for a theme that deals out several. `chosen` is how thick
   * a card has its rings: what the theme draws itself stays as it is.
   */
  gauge(number: () => number, chosen?: CardLook["ringThick"]): Drawing | undefined {
    const { style = "arc", vary = [] } = this.#whole.elements.gauge ?? {};
    const dealt = Array.isArray(vary) && vary.length > 0 ? this.own(vary[number() % vary.length]) : undefined;
    const found = dealt ?? this.own("gauge");
    if (found?.slots.has("number")) return found;
    const by = Math.min(Math.max(Number(chosen ?? this.#whole.elements.rings?.thick) || 1, 0.3), 2);
    return this.#from(GAUGES, style, by);
  }

  #from(all: Record<string, string>, name: string, thick = 1): Drawing | undefined {
    const key = thick === 1 ? name : `${name} ${thick}`;
    const known = this.#ready.get(key);
    const text = own(all, name);
    if (known || text === undefined || this.#ready.has(key)) return known;
    let made: Drawing | undefined;
    try {
      made = readDrawing(thickened(text, thick), this.#whole.palette);
    } catch (error) {
      // It is our own, so it is the theme's colours it can't be drawn in.
      console.info(`The drawing ${name} isn't there in this theme: ${error}`);
    }
    this.#ready.set(key, made);
    return made;
  }
}
