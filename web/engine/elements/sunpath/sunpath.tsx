import { useId } from "react";
import type { Sunpath } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { common } from "../common";

const MINUTE = 60_000;
/** The way in the drawing: where it begins, how far it goes and how high, and the line that it comes up from. */
const [LEFT, LONG, HIGH, GROUND] = [14, 172, 66, 80];
const numberOr = (value: unknown) => (typeof value === "number" && Number.isFinite(value) ? value : undefined);

const placeAt = (share: number) => [LEFT + share * LONG, GROUND - Math.sin(share * Math.PI) * HIGH] as const;
const WAY = Array.from({ length: 49 }, (_, i) => placeAt(i / 48).map((one) => one.toFixed(1)));
const PATH = `M${WAY.map((point) => point.join(" ")).join("L")}`;

/** The way of the sun from where it rises to where it sets. Before and after that no sun is in it. On a day when it doesn't set it is at the top. */
export function SunpathElement({ spec, scope }: { spec: Sunpath; scope: Scope }) {
  const id = useId();
  const start = (node: HTMLDivElement) => {
    const [rise, set] = spec.sunpath.map((name) => scope.raw(name));
    const stays = spec.stays === undefined ? undefined : scope.raw(spec.stays);
    const [sun, gone] = [node.querySelector(".sun") as SVGElement, node.querySelector(".gone") as SVGElement];
    return (look: Look) => {
      const [from, to] = [numberOr(rise(look).value), numberOr(set(look).value)];
      const all = stays?.(look).value;
      // It moves once a minute: more nobody sees.
      const now = Math.floor(look.now() / MINUTE) * MINUTE;
      const isKnown = from !== undefined && to !== undefined && to > from;
      const share = isKnown ? (now - from) / (to - from) : undefined;
      const isUp = share !== undefined && share >= 0 && share <= 1;
      const place = isUp ? share : all === "up" ? 0.5 : undefined;
      if (place !== undefined) {
        const [x, y] = placeAt(place);
        sun.style.setProperty("transform", `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px)`);
      }
      const past = all === "up" ? 1 : share === undefined ? 0 : Math.min(Math.max(share, 0), 1);
      // The round end of the line would be seen before the sun is up.
      gone.setAttribute("width", (past === 0 ? 0 : past === 1 ? 200 : LEFT + past * LONG).toFixed(1));
      mark(sun, "data-gone", place === undefined ? "" : undefined);
      const stayed =
        all === "up" ? "The sun doesn't set today" : all === "down" ? "The sun doesn't rise today" : undefined;
      const isSaid = isKnown || stayed !== undefined;
      const words = !isSaid ? "No sunrise and sunset" : (stayed ?? (isUp ? "The sun is up" : "The sun is down"));
      mark(node, "aria-label", words);
      mark(node, "data-none", isSaid ? undefined : "");
    };
  };
  return (
    <div className="sunpath" role="img" {...common(spec)} ref={scope.write(start)}>
      <svg viewBox="0 0 200 92" aria-hidden="true">
        <clipPath id={id}>
          <rect className="gone" x="0" y="0" width="0" height="92" />
        </clipPath>
        <path className="day" clipPath={`url(#${id})`} d={`${PATH}Z`} />
        <path className="way" d={PATH} />
        <path className="way past" clipPath={`url(#${id})`} d={PATH} />
        <path className="ground" d={`M4 ${GROUND}H196`} />
        <g className="sun">
          <circle className="glow" r="10" />
          <circle r="5.5" />
        </g>
      </svg>
    </div>
  );
}
