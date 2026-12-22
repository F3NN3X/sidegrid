import type { Swatch } from "../../../formats/types";
import type { Scope } from "../../scope";
import { paint } from "../../theme/paint";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { common } from "../common";
import { SERIES } from "../share/share";

/** A dot in the colour share uses for the item with this number, or in the colour a value holds. */
export function SwatchElement({ spec, scope }: { spec: Swatch; scope: Scope }) {
  const start = (node: HTMLElement) => {
    const read = scope.raw(spec.swatch);
    return (look: Look) => {
      const [{ value, isOld }, outfit] = [read(look), scope.worn(look)];
      mark(node, "data-old", isOld ? "" : undefined);
      const color =
        typeof value === "number" && Number.isInteger(value) && value > 0
          ? `var(--own-series-${((value - 1) % SERIES) + 1})`
          : // What comes from the data is a colour that can be checked, or none.
            paint(value, "shape", outfit?.whole.palette ?? {});
      if (color) node.style.setProperty("background", color);
      else node.style.removeProperty("background");
    };
  };
  return (
    <i className="swatch" aria-hidden="true" {...common(spec)} data-size={spec.size ?? "S"} ref={scope.write(start)} />
  );
}
