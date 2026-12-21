import type { Gauge } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { common } from "../common";
import { Figure, figure } from "../number/number";
import { Line } from "../text/text";

/** A ring that fills from the top, with its number in the middle. Themes that draw their own gauge come later. */
export function GaugeElement({ spec, scope }: { spec: Gauge; scope: Scope }) {
  const start = (node: HTMLDivElement) => {
    const ring = node.querySelector(".filled") as SVGCircleElement;
    const middle = node.querySelector(".number") as HTMLElement;
    const write = figure(middle, scope);
    const [read, readState] = [scope.value(spec.gauge, spec), scope.states(spec.state)];
    return (look: Look) => {
      const now = read(look);
      write(now, readState(look));
      // The longer the number, the smaller it is written, so it stays inside the ring.
      middle.style.setProperty("--length", middle.getAttribute("data-length"));
      mark(node, "data-role", middle.getAttribute("data-role") ?? undefined);
      mark(ring.parentElement as Element, "data-old", now.isOld ? "" : undefined);
      mark(ring, "data-empty", now.share === 0 ? "" : undefined);
      ring.style.setProperty("stroke-dashoffset", (100 - now.share * 100).toFixed(2));
    };
  };
  const label = spec.label ?? scope.label(spec.gauge);
  return (
    <div className="gauge" {...common(spec)} ref={scope.write(start)}>
      <svg viewBox="0 0 100 100" aria-hidden="true">
        <circle className="track" cx="50" cy="50" r="45" />
        <circle className="filled" cx="50" cy="50" r="45" pathLength="100" transform="rotate(-90 50 50)" />
      </svg>
      <div className="middle">
        <div className="number">
          <Figure />
        </div>
        {label && <Line part="label" template={label} scope={scope} />}
      </div>
    </div>
  );
}
