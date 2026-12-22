import { useMemo } from "react";
import type { Backdrop } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { shows } from "../image/image";

/** A picture from the data behind all of a card or of one element, faint so the text on it can be read. A video comes later. */
export function BackdropLayer({ spec, scope }: { spec: Backdrop; scope: Scope }) {
  const ref = useMemo(
    () => (node: HTMLDivElement | null) => {
      if (!node || !spec.image) return undefined;
      const read = scope.raw(spec.image);
      const holds = spec.if === undefined ? undefined : scope.condition(spec.if);
      const picture = node.firstElementChild as HTMLImageElement;
      const shown = shows(picture, scope.source, (isThere) => mark(node, "data-there", isThere ? "" : undefined));
      const stop = scope.add((look: Look) => {
        const { value, isOld } = read(look);
        const name = holds?.(look) !== false && typeof value === "string" && value !== "" ? value : undefined;
        mark(node, "data-wanted", name === undefined ? undefined : "");
        shown.show(name);
        mark(node, "data-old", isOld ? "" : undefined);
      });
      return () => {
        stop();
        shown.end();
      };
    },
    [scope, spec],
  );
  return (
    <div className="backdrop" aria-hidden="true" data-drift={spec.drift ? "" : undefined} ref={ref}>
      <img alt="" draggable={false} />
    </div>
  );
}
