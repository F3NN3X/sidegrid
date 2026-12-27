import type { Range } from "../../../formats/types";
import type { Scope, Shown } from "../../scope";
import type { Look } from "../../values/readers";
import { mark, states } from "../../write";
import { common } from "../common";

/** How much farther than the highest a scale goes that has no top of its own. */
const ABOVE = 1.1;
const numberIn = (one: Shown) => (typeof one.value === "number" ? one.value * one.how.times : undefined);

/** The scale of the values themselves. */
function scaleOf(all: Shown[]): [low: number | undefined, high: number | undefined] {
  const numbers = all.map(numberIn).filter((one) => one !== undefined);
  if (numbers.length === 0) return [undefined, undefined];
  const { low, high } = all[0].ends;
  return [low ?? Math.min(0, ...numbers), high ?? Math.max(0, ...numbers) * ABOVE];
}

const share = (value: number, low: number, high: number) => Math.min(Math.max((value - low) / (high - low), 0), 1);

/** A stretch of a scale that others have too, such as each day's temperatures in those of the week. */
export function RangeElement({ spec, scope }: { spec: Range; scope: Scope }) {
  const start = (node: HTMLDivElement) => {
    const [fill, here] = node.children as unknown as HTMLElement[];
    const names = [...spec.range, ...(spec.within ?? []), ...(spec.mark ? [spec.mark] : [])];
    const [reads, readState] = [names.map((name) => scope.value(name)), scope.states(spec.state)];
    return (look: Look) => {
      mark(node, "data-reveal", scope.worn(look)?.whole.elements.bar?.reveal ? "" : undefined);
      const all = reads.map((read) => read(look));
      const [from, to] = all.map(numberIn);
      const [low, high] = spec.within ? all.slice(2, 4).map(numberIn) : scaleOf(all);
      const at = spec.mark ? numberIn(all[all.length - 1]) : undefined;
      const isKnown = from !== undefined && to !== undefined && low !== undefined && high !== undefined && high > low;
      mark(fill, "data-empty", isKnown ? undefined : "");
      const given = readState(look);
      mark(fill, "data-state", states(...given));
      scope.means(node, ...given);
      mark(node, "data-old", all.some((one) => one.isOld) ? "" : undefined);
      if (here) mark(here, "data-empty", isKnown && at !== undefined ? undefined : "");
      if (!isKnown) return;
      if (at !== undefined) here?.style.setProperty("--at", share(at, low, high).toFixed(4));
      fill.style.setProperty("--from", share(Math.min(from, to), low, high).toFixed(4));
      fill.style.setProperty("--to", share(Math.max(from, to), low, high).toFixed(4));
    };
  };
  return (
    <div className="bar range" data-part="bar" {...common(spec)} data-size={spec.size ?? "S"} ref={scope.write(start)}>
      <div data-part="bar-fill" />
      {spec.mark && <i className="here" />}
    </div>
  );
}
