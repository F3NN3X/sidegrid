import { type CSSProperties, useMemo } from "react";
import type { Image } from "../../../formats/types";
import { setRound } from "../../frames";
import type { Scope } from "../../scope";
import { InSize } from "../../theme/sized";
import { tintOf } from "../../theme/tint";
import type { Look } from "../../values/readers";
import { mark, say } from "../../write";
import { common } from "../common";
import { roundOf } from "../symbol/symbol";

/** The part of the theme each is. A record is round in all of them. */
const PARTS = { plain: undefined, cover: "cover", avatar: "avatar", disc: undefined, record: undefined };

/** Of a name, the first letters of its first two words. */
const lettersOf = (name: string) =>
  name
    .split(/\s+/)
    .slice(0, 2)
    .map((word) => [...word][0] ?? "")
    .join("")
    .toUpperCase();

/** Shows pictures in `node`. */
export const shows = (node: HTMLImageElement, source: Scope["source"], changed: (isThere: boolean) => void) =>
  new InSize(source, node.parentElement as Element, (now) => {
    if (now) node.src = now.url;
    else node.removeAttribute("src");
    changed(now !== undefined);
  });

/** A picture from a value. Until it is there, and when there is none, the first letters of a name. */
export function ImageElement({ spec, scope }: { spec: Image; scope: Scope }) {
  const { style = "plain", fit = style === "plain" ? "contain" : "cover", ratio, letters, align, spin, size } = spec;
  const { whole, tint, across } = spec;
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
      const shown = shows(picture, scope.source, (isThere) => mark(node, "data-there", isThere ? "" : undefined));
      const stop = scope.add((look: Look) => {
        const { value, isOld } = read(look);
        const wanted = typeof value === "string" && value !== "" ? value : undefined;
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
        scope.means(node);
      };
    },
    [scope, spec.image, spec.state, letters, spin, whole, tint],
  );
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
        </span>
        {style === "record" && <span className="arm" />}
      </span>
    </span>
  );
}
