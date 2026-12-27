import { type CSSProperties, useMemo } from "react";
import type { Image } from "../../../formats/types";
import { setRound } from "../../frames";
import type { Scope } from "../../scope";
import { Shown } from "../../theme/pictures";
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
export const shows = (
  node: HTMLImageElement,
  source: Scope["source"],
  changed: (isThere: boolean, isRefused: boolean) => void,
) =>
  new Shown(source, (now, isRefused) => {
    if (now) node.src = now.url;
    else node.removeAttribute("src");
    changed(now !== undefined, isRefused);
  });

/** A picture from a value. Until it is there, and when there is none, the first letters of a name. One from the internet that doesn't come says so. */
export function ImageElement({ spec, scope }: { spec: Image; scope: Scope }) {
  const { style = "plain", fit = style === "plain" ? "contain" : "cover", ratio, letters, align, spin, size } = spec;
  const ref = useMemo(
    () => (node: HTMLSpanElement | null) => {
      if (!node) return undefined;
      const [read, readState] = [scope.raw(spec.image), scope.states(spec.state)];
      const name = letters === undefined ? undefined : scope.text(letters);
      const turns = typeof spin === "string" ? scope.value(spin) : undefined;
      const [box, picture, text] = [
        node.firstElementChild as Element,
        node.querySelector("img") as HTMLImageElement,
        node.querySelector(".letters") as Element,
      ];
      let wanted: string | undefined;
      const shown = shows(picture, scope.source, (isThere, isRefused) => {
        mark(node, "data-there", isThere ? "" : undefined);
        // One of the server's own is another one soon. An address stays as it is, and somebody has to know.
        const isSaid = isRefused && !scope.source.isTried && wanted?.startsWith("https://");
        mark(node, "data-refused", isSaid ? "" : undefined);
      });
      const stop = scope.add((look: Look) => {
        const { value, isOld } = read(look);
        const next = typeof value === "string" && value !== "" ? value : undefined;
        // Nobody knows yet whether another one comes.
        if (next !== wanted) mark(node, "data-refused", undefined);
        wanted = next;
        shown.show(wanted);
        mark(node, "data-wanted", wanted);
        if (name) say(text, lettersOf(name(look).text));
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
    [scope, spec.image, spec.state, letters, spin],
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
      ref={ref}
    >
      <span className="shown" data-part={PARTS[style]}>
        <span className="view">
          <img alt="" draggable={false} />
          <span className="letters" />
          <span className="refused">This picture can't be shown</span>
        </span>
        {style === "record" && <span className="arm" />}
      </span>
    </span>
  );
}
