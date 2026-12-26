import { type CSSProperties, useEffect, useMemo, useRef } from "react";
import type { Backdrop, CardBackdrop } from "../../../formats/types";
import type { Scope } from "../../scope";
import { middleOf } from "../../theme/paint";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { shows } from "../image/image";
import { switchOf } from "../sound/given";

/** How much of it is seen, and how sharp it is, when the card says so. */
const looks = ({ dim, blur, middle }: CardBackdrop): CSSProperties => ({
  ...(middle && { objectPosition: middleOf(middle) }),
  ...(dim !== undefined && { opacity: 1 - dim / 100 }),
  // Its edges, where the blur has nothing to go on, are outside.
  ...(blur ? { filter: `blur(${blur}px)`, scale: "1.1" } : undefined),
});

/** A picture from the data behind all of a card or of one element, faint so the text on it can be read. */
export function BackdropLayer({ spec, own = {}, scope }: { spec: Backdrop; own?: CardBackdrop; scope: Scope }) {
  const ref = useMemo(
    () => (node: HTMLDivElement | null) => {
      // An installed package from an earlier beta can be without a picture.
      if (!node || !spec.image) return undefined;
      const read = scope.raw(spec.image);
      const holds = spec.if === undefined ? undefined : scope.condition(spec.if);
      const drifts = switchOf(scope, spec.drift);
      const picture = node.firstElementChild as HTMLImageElement;
      const shown = shows(picture, scope.source, (isThere) => mark(node, "data-there", isThere ? "" : undefined));
      const stop = scope.add((look: Look) => {
        const { value, isOld } = read(look);
        const name = holds?.(look) !== false && typeof value === "string" && value !== "" ? value : undefined;
        mark(node, "data-wanted", name);
        shown.show(name);
        mark(node, "data-old", isOld ? "" : undefined);
        mark(node, "data-drift", drifts(look) ? "" : undefined);
      });
      return () => {
        stop();
        shown.end();
      };
    },
    [scope, spec],
  );
  return (
    <div className="backdrop" aria-hidden="true" ref={ref}>
      <img alt="" draggable={false} style={looks(own)} />
    </div>
  );
}

/** The picture the user put behind this card, in place of the widget's own. */
export function OwnBackdrop({ picture, scope, ...own }: CardBackdrop & { picture: string; scope: Scope }) {
  const node = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const layer = node.current as HTMLDivElement;
    const shown = shows(layer.firstElementChild as HTMLImageElement, scope.source, (isThere) =>
      mark(layer, "data-there", isThere ? "" : undefined),
    );
    const stop = shown.follow(picture, (run) => scope.add(run));
    return () => {
      stop();
      shown.end();
    };
  }, [picture, scope]);
  return (
    <div className="backdrop" aria-hidden="true" ref={node}>
      <img alt="" draggable={false} style={looks(own)} />
    </div>
  );
}
