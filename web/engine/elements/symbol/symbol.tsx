import type { Symbol as SymbolSpec } from "../../../formats/types";
import { setRound } from "../../frames";
import { Icon } from "../../icons/icon";
import { LOGOS } from "../../icons/logos";
import { pace } from "../../pace";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark, states } from "../../write";
import { common, givenRole } from "../common";
import { goesSmoothly } from "../trend/trend";

/** The shortest a round takes: nothing on a page goes round faster than once a second. */
const ROUND = 1000;

/** How long a round takes for this speed in rpm, or for a value that is on. Undefined for what stands still. */
export function roundOf(value: unknown): string | undefined {
  const speed = value === true ? 30 : typeof value === "number" ? value : 0;
  return speed > 0 ? `${Math.max(60_000 / speed, ROUND)}ms` : undefined;
}

export function SymbolElement({ spec, scope }: { spec: SymbolSpec; scope: Scope }) {
  const { spin, state, fill, size = "M" } = spec;
  const start = (node: HTMLSpanElement) => {
    const readState = scope.states(state);
    const read = typeof spin === "string" ? scope.value(spin) : undefined;
    const readFill = fill === undefined ? undefined : scope.value(fill);
    return (look: Look) => {
      const round = roundOf(read ? read(look).value : spin);
      const now = readState(look);
      mark(node, "data-state", states(...now));
      const full = readFill?.(look);
      scope.means(node, full?.state, ...now);
      if (full) {
        mark(node, "data-role", givenRole(now) ?? full.role);
        mark(node, "data-old", full.isOld ? "" : undefined);
        pace(node, full.share, { long: 1, isSmooth: () => goesSmoothly(scope, look, node) });
        node.style.setProperty("--share", full.share.toFixed(4));
      }
      mark(node, "data-spins", round ? "" : undefined);
      if (round) setRound(node, round);
    };
  };
  const logo = spec.logo && LOGOS[spec.logo];
  if (logo)
    return (
      <span className="symbol" {...common(spec)} data-size={size} data-logo="">
        <svg viewBox={logo.box} role="img" aria-label={logo.title}>
          <path d={logo.path} />
        </svg>
      </span>
    );
  return (
    <span className="symbol" {...common(spec)} data-size={size} data-fills={fill && ""} ref={scope.write(start)}>
      <Icon name={spec.symbol} scope={scope} isWhole={fill !== undefined} />
      {fill !== undefined && <Icon name={spec.symbol} scope={scope} isWhole />}
    </span>
  );
}
