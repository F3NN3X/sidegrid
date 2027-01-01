import { type CSSProperties, useLayoutEffect, useMemo } from "react";
import type { Rings } from "../../../formats/types";
import { Element } from "../../element";
import { pace } from "../../pace";
import { useRead } from "../../read";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { common, givenRole, isLoud } from "../common";
import { goesSmoothly } from "../trend/trend";

const MOST = 4;

/** Which rings are there now, by their places. */
function useThere({ rings, when }: Rings, scope: Scope): string {
  const read = useMemo(() => {
    const all = rings.map((_, i) => {
      const one = when?.[i] ?? true;
      return one === true ? () => true : scope.condition(one);
    });
    return (look: Look) => all.flatMap((holds, i) => (holds(look) ? [i] : [])).join();
  }, [rings, when, scope]);
  const there = useRead(scope, read);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another number of rings leaves the middle another room.
  useLayoutEffect(() => when && scope.reshaped(), [there, scope]);
  return there;
}

/** Where the rings lie in a square of 100: each a thickness and a gap inside the one before. */
function placesOf(count: number) {
  const thick = Math.min(8, 18 / count);
  const step = thick * 1.25;
  return { thick, radius: (i: number) => 49 - thick / 2 - i * step, hole: 2 * (49 - count * step) };
}

/** Up to four values as rings inside each other, the first outermost, with an element in the open space. */
export function RingsElement({ spec, scope }: { spec: Rings; scope: Scope }) {
  const there = useThere(spec, scope).split(",");
  // A setting that is left empty names no value: that is no ring, and the others have its room.
  const all = spec.rings.map((name, i) => ({ name, role: spec.roles?.[i], i }));
  const given = all.filter(
    ({ name, i }) => there.includes(`${i}`) && !(name.startsWith("{") && scope.now(scope.names.whole(name)) === ""),
  );
  const kept = given.slice(0, MOST);
  const names = kept.map(({ name }) => name);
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
        const own = kept[i].role ?? (kept[i].i > 0 ? `series-${kept[i].i + 1}` : now.role);
        mark(rings[i], "data-role", givenRole(given) ?? (isLoud(now.role) ? now.role : own));
        mark(rings[i], "data-old", now.isOld ? "" : undefined);
        mark(filled, "data-empty", share === 0 ? "" : undefined);
        pace(filled, share, { box: node, long: Math.PI, isSmooth: () => goesSmoothly(scope, look, node) });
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
