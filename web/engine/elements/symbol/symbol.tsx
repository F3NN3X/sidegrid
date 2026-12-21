import type { Symbol as SymbolSpec } from "../../../formats/types";
import { Icon } from "../../icons/icon";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark, states } from "../../write";
import { common } from "../common";

/** The shortest a round takes: nothing on a page goes round faster than once a second. */
const ROUND = 1000;

export function SymbolElement({ spec, scope }: { spec: SymbolSpec; scope: Scope }) {
  const { spin, state, size = "M" } = spec;
  const start = (node: HTMLSpanElement) => {
    const readState = scope.states(state);
    const read = typeof spin === "string" ? scope.value(spin) : undefined;
    return (look: Look) => {
      const value = read ? read(look).value : spin;
      const speed = value === true ? 30 : typeof value === "number" ? value : 0;
      const now = readState(look);
      mark(node, "data-state", states(...now));
      scope.means(node, ...now);
      mark(node, "data-spins", speed > 0 ? "" : undefined);
      if (speed > 0) node.style.setProperty("--round", `${Math.max(60_000 / speed, ROUND)}ms`);
    };
  };
  return (
    <span className="symbol" {...common(spec)} data-size={size} ref={scope.write(start)}>
      <Icon name={spec.symbol} scope={scope} />
    </span>
  );
}
