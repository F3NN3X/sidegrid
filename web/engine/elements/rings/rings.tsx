import type { CSSProperties } from "react";
import type { Rings } from "../../../formats/types";
import { Element } from "../../element";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { common, isLoud } from "../common";

const MOST = 4;

/** Where the rings lie in a square of 100: each a thickness and a gap inside the one before. */
function placesOf(count: number) {
  const thick = Math.min(8, 18 / count);
  const step = thick * 1.25;
  return { thick, radius: (i: number) => 49 - thick / 2 - i * step, hole: 2 * (49 - count * step) };
}

/** Up to four values as rings inside each other, the first outermost, with an element in the open space. */
export function RingsElement({ spec, scope }: { spec: Rings; scope: Scope }) {
  const names = spec.rings.slice(0, MOST);
  const { thick, radius, hole } = placesOf(names.length);
  const start = (node: HTMLDivElement) => {
    const reads = names.map((name) => scope.value(name, spec));
    const readState = scope.states(spec.state);
    const rings = [...node.querySelectorAll<SVGGElement>("svg > g")];
    return (look: Look) => {
      const given = readState(look);
      const states = reads.map((read, i) => {
        const now = read(look);
        const filled = rings[i].lastElementChild as SVGCircleElement;
        // Without a top nothing says how full it is.
        const share = now.state === "missing" || now.ends.high === undefined ? 0 : now.share;
        const own = spec.roles?.[i] ?? (i > 0 ? `series-${i + 1}` : now.role);
        mark(rings[i], "data-role", given.find(isLoud) ?? (isLoud(now.role) ? now.role : own));
        mark(rings[i], "data-old", now.isOld ? "" : undefined);
        mark(filled, "data-empty", share === 0 ? "" : undefined);
        filled.style.setProperty("stroke-dashoffset", (100 - share * 100).toFixed(2));
        return now.state;
      });
      scope.means(node, ...states, ...given);
    };
  };
  const { style, ...rest } = common(spec);
  return (
    <div
      className="rings"
      {...rest}
      style={{ ...style, "--hole": hole.toFixed(1) } as CSSProperties}
      ref={scope.write(start)}
    >
      <svg viewBox="0 0 100 100" aria-hidden="true">
        {names.map((_, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: the rings of a widget keep their order.
          <g key={i} strokeWidth={thick}>
            <circle className="track" cx="50" cy="50" r={radius(i)} />
            <circle className="filled" cx="50" cy="50" r={radius(i)} pathLength="100" transform="rotate(-90 50 50)" />
          </g>
        ))}
      </svg>
      {spec.middle && (
        <div className="middle">
          <Element spec={spec.middle} scope={scope} />
        </div>
      )}
    </div>
  );
}
