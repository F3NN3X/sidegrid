import type { Range } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark, states } from "../../write";
import { common } from "../common";

const share = (value: number, low: number, high: number) => Math.min(Math.max((value - low) / (high - low), 0), 1);

/** A stretch of a scale that others have too, such as each day's temperatures in those of the week. */
export function RangeElement({ spec, scope }: { spec: Range; scope: Scope }) {
  const start = (node: HTMLDivElement) => {
    const fill = node.firstElementChild as HTMLElement;
    const [ends, readState] = [
      [...spec.range, ...spec.within].map((name) => scope.value(name)),
      scope.states(spec.state),
    ];
    return (look: Look) => {
      mark(node, "data-reveal", scope.worn(look)?.whole.elements.bar?.reveal ? "" : undefined);
      const all = ends.map((read) => read(look));
      const [from, to, low, high] = all.map((one) => (typeof one.value === "number" ? one.value : undefined));
      const isKnown = from !== undefined && to !== undefined && low !== undefined && high !== undefined && high > low;
      mark(fill, "data-empty", isKnown ? undefined : "");
      const given = readState(look);
      mark(fill, "data-state", states(...given));
      scope.means(node, ...given);
      mark(node, "data-old", all.some((one) => one.isOld) ? "" : undefined);
      if (!isKnown) return;
      fill.style.setProperty("--from", share(Math.min(from, to), low, high).toFixed(4));
      fill.style.setProperty("--to", share(Math.max(from, to), low, high).toFixed(4));
    };
  };
  return (
    <div className="bar range" data-part="bar" {...common(spec)} data-size={spec.size ?? "S"} ref={scope.write(start)}>
      <div data-part="bar-fill" />
    </div>
  );
}
