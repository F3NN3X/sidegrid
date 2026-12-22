import { useId } from "react";
import type { Blocks } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Point } from "../../values/past";
import type { Look } from "../../values/readers";
import { reading } from "../../values/reading";
import { mark } from "../../write";
import { common } from "../common";

/** The mean of the readings in each block. Where none came, the one before holds; after a gap there is none. */
function means(points: Point[], from: number, to: number, count: number): (number | undefined)[] {
  const all = Array.from({ length: count }, () => ({ sum: 0, count: 0, endsInGap: false }));
  let before: number | undefined;
  for (const [at, value] of points) {
    const i = Math.floor(((at - from) / (to - from)) * count);
    if (i < 0) before = value ?? undefined;
    else {
      const block = all[Math.min(i, count - 1)];
      block.endsInGap = value === null;
      if (value !== null) {
        block.sum += value;
        block.count++;
      }
    }
  }
  return all.map((block) => {
    const mean = block.count > 0 ? block.sum / block.count : block.endsInGap ? undefined : before;
    before = block.endsInGap ? undefined : mean;
    return mean;
  });
}

/** A value's past as blocks side by side, each in the colour of its level. */
export function BlocksElement({ spec, scope }: { spec: Blocks; scope: Scope }) {
  const key = useId();
  const start = (node: HTMLDivElement) => {
    const { minutes = 30, count = 40 } = spec;
    const span = typeof minutes === "number" ? undefined : scope.value(minutes);
    const minutesOf = (look: Look) => (span ? Number(span(look).value) || 30 : Number(minutes));
    const read = scope.past(spec.blocks, spec, minutesOf, key);
    node.append(...Array.from({ length: count }, () => document.createElement("i")));
    node.style.setProperty("--count", String(count));
    return (look: Look) => {
      const { now, points, from, to } = read(look);
      const { how, ends } = now;
      const scale = { ends, around: { low: ends.low ?? 0, high: ends.high ?? 0 } };
      means(points, from, to, count).forEach((mean, i) => {
        // The points have been multiplied as the value was: a reading does that once more.
        const role = mean === undefined ? undefined : reading(mean / how.times, how, scale, scope.units, 0).role;
        mark(node.children[i], "data-role", role);
      });
      mark(node, "data-old", now.isOld ? "" : undefined);
      scope.means(node, now.state);
    };
  };
  return <div className="blocks" aria-hidden="true" {...common(spec)} ref={scope.write(start)} />;
}
