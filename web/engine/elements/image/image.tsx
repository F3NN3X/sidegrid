import { type CSSProperties, useContext, useLayoutEffect, useMemo, useRef } from "react";
import type { Image } from "../../../formats/types";
import { setRound } from "../../frames";
import type { Scope } from "../../scope";
import { Behind, Covered, Dark } from "../../seen";
import { InSize } from "../../theme/sized";
import { tintOf } from "../../theme/tint";
import type { Look } from "../../values/readers";
import { mark, say } from "../../write";
import { common, lettersOf } from "../common";
import { roundOf } from "../symbol/symbol";

/** The part of the theme each is. A record is round in all of them. */
const PARTS = {
  plain: undefined,
  cover: "cover",
  avatar: "avatar",
  disc: undefined,
  record: undefined,
  artwork: undefined,
};

/** What has the place of a picture, also before it is there: a layer behind a card isn't drawn until then. */
const placeOf = (node: Element) => (node.closest(".backdrop") ?? node).parentElement as Element;

/** Shows pictures in `node`. With `waits` each only shortly before it can be seen. */
export const shows = (
  node: HTMLImageElement,
  source: Scope["source"],
  changed: (isThere: boolean, isRefused: boolean) => void,
  waits?: boolean,
) =>
  new InSize(
    source,
    placeOf(node),
    (now, isRefused) => {
      if (now) node.src = now.url;
      else node.removeAttribute("src");
      changed(now !== undefined, isRefused);
    },
    waits,
  );

/** A picture from a value. Until it is there, and when there is none, the first letters of a name. One from the internet that doesn't come says so. */
export function ImageElement({ spec, scope }: { spec: Image; scope: Scope }) {
  const {
    style = "plain",
    fit = style === "plain" || style === "artwork" ? "contain" : "cover",
    ratio,
    letters,
    align,
    spin,
    size,
  } = spec;
  const { whole, tint, across, waits = false } = spec;
  const isCovered = [useContext(Dark), useContext(Covered), useContext(Behind)].some(Boolean);
  const waiting = useRef<InSize>(undefined);
  const ref = useMemo(
    () => (node: HTMLSpanElement | null) => {
      if (!node) return undefined;
      const [read, readState] = [scope.raw(spec.image), scope.states(spec.state)];
      const name = letters === undefined ? undefined : scope.text(letters);
      const colored = tint === undefined ? undefined : scope.raw(tint);
      const turns = typeof spin === "string" ? scope.value(spin) : undefined;
      const [box, picture, text] = [
        node.firstElementChild as Element,
        node.querySelector("img") as HTMLImageElement,
        node.querySelector(".letters") as Element,
      ];
      let wanted: string | undefined;
      const changed = (isThere: boolean, isRefused: boolean) => {
        mark(node, "data-there", isThere ? "" : undefined);
        // One of the server's own is another one soon. An address stays as it is, and somebody has to know.
        const isSaid = isRefused && !scope.source.isTried && wanted?.startsWith("https://");
        mark(node, "data-refused", isSaid ? "" : undefined);
      };
      const shown = shows(picture, scope.source, changed, waits);
      if (waits) waiting.current = shown;
      const stop = scope.add((look: Look) => {
        const { value, isOld } = read(look);
        const next = typeof value === "string" && value !== "" ? value : undefined;
        // Nobody knows yet whether another one comes.
        if (next !== wanted) mark(node, "data-refused", undefined);
        wanted = next;
        shown.show(wanted);
        mark(node, "data-wanted", wanted);
        if (name) say(text, whole ? name(look).text : lettersOf(name(look).text));
        const color = colored && tintOf({}, colored(look).value);
        mark(node, "data-tinted", color ? "" : undefined);
        if (color) node.style.setProperty("--own-tint", color);
        const now = readState(look);
        mark(box, "data-state", now.join(" ") || undefined);
        scope.means(node, ...now);
        mark(node, "data-old", isOld ? "" : undefined);
        const round = roundOf(turns ? turns(look).value : spin);
        mark(node, "data-spins", round ? "" : undefined);
        if (round) setRound(node, round);
      });
      return () => {
        stop();
        shown.end();
        waiting.current = undefined;
        scope.means(node);
      };
    },
    [scope, spec.image, spec.state, letters, spin, whole, tint, waits],
  );
  // biome-ignore lint/correctness/useExhaustiveDependencies: another `ref` has made another one, which knows nothing of it yet.
  useLayoutEffect(() => waiting.current?.cover(isCovered), [isCovered, ref]);
  const { style: room, ...rest } = common(spec);
  // Nobody knows the shape of a plain one before it is there, so it has all the room and lies in that.
  const shape = ratio ?? (style === "plain" ? undefined : "1");
  return (
    <span
      className="picture"
      {...rest}
      style={{ ...room, "--ratio": shape } as CSSProperties}
      data-shaped={shape === undefined ? undefined : ""}
      data-look={style}
      data-size={size}
      data-align={align}
      data-fit={fit}
      data-whole={whole ? "" : undefined}
      data-across={across ? "" : undefined}
      ref={ref}
    >
      <span className="shown" data-part={PARTS[style]}>
        <span className="view">
          <img alt="" draggable={false} />
          <span className="letters" />
          <span className="refused">Picture unavailable. Check Library in Studio.</span>
        </span>
        {style === "record" && <span className="arm" />}
      </span>
    </span>
  );
}
