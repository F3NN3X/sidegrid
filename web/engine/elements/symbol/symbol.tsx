import type { Symbol as SymbolSpec } from "../../../formats/types";
import { Icon } from "../../icons/icon";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark, states } from "../../write";
import { common } from "../common";

/** The shortest a round takes: nothing on a page goes round faster than once a second. */
const ROUND = 1000;

/** How long a round takes for this speed in rpm, or for a value that is on. Undefined for what stands still. */
export function roundOf(value: unknown): string | undefined {
  const speed = value === true ? 30 : typeof value === "number" ? value : 0;
  return speed > 0 ? `${Math.max(60_000 / speed, ROUND)}ms` : undefined;
}

export function SymbolElement({ spec, scope }: { spec: SymbolSpec; scope: Scope }) {
  const { spin, state, size = "M" } = spec;
  const start = (node: HTMLSpanElement) => {
    const readState = scope.states(state);
    const read = typeof spin === "string" ? scope.value(spin) : undefined;
    return (look: Look) => {
      const round = roundOf(read ? read(look).value : spin);
      const now = readState(look);
      mark(node, "data-state", states(...now));
      scope.means(node, ...now);
      mark(node, "data-spins", round ? "" : undefined);
      if (round) node.style.setProperty("--round", round);
    };
  };
  return (
    <span className="symbol" {...common(spec)} data-size={size} ref={scope.write(start)}>
      <Icon name={spec.symbol} scope={scope} />
    </span>
  );
}
