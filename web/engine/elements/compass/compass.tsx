import type { Compass } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { common } from "../common";

const POINTS = ["N", "E", "S", "W"];

/** A compass, with the wind as an arrow from where it comes to where it goes. While nobody knows that, there is no arrow. */
export function CompassElement({ spec, scope }: { spec: Compass; scope: Scope }) {
  const start = (node: HTMLDivElement) => {
    const read = scope.raw(spec.compass);
    const arrow = node.querySelector(".arrow") as SVGElement;
    /** As it was turned last: from 350 to 10 degrees it goes on by 20, and not all the way back. */
    let turned: number | undefined;
    return (look: Look) => {
      const { value, isOld } = read(look);
      const from = typeof value === "number" && Number.isFinite(value) ? value : undefined;
      if (from !== undefined) {
        const by = turned === undefined ? from : ((((from - turned) % 360) + 540) % 360) - 180;
        turned = (turned ?? 0) + by;
        arrow.style.setProperty("transform", `rotate(${turned}deg)`);
      }
      mark(node, "aria-label", from === undefined ? "No wind direction" : `Wind from ${Math.round(from)} degrees`);
      mark(node, "data-none", from === undefined ? "" : undefined);
      mark(node, "data-old", from !== undefined && isOld ? "" : undefined);
    };
  };
  return (
    <div className="compass" role="img" {...common(spec)} ref={scope.write(start)}>
      <svg viewBox="0 0 100 100" aria-hidden="true">
        <circle className="face" cx="50" cy="50" r="36" />
        {Array.from({ length: 16 }, (_, i) => (
          <line
            // biome-ignore lint/suspicious/noArrayIndexKey: there are always sixteen.
            key={i}
            className={i % 4 === 0 ? "tick main" : "tick"}
            x1="50"
            x2="50"
            y1="14"
            y2={i % 4 === 0 ? 20 : 17.5}
            transform={`rotate(${i * 22.5} 50 50)`}
          />
        ))}
        <g className="arrow">
          <path d="M50 24V66" />
          <path className="head" d="M50 78L41 60L50 65L59 60Z" />
        </g>
      </svg>
      {POINTS.map((point) => (
        <span key={point} data-point={point} data-part="label">
          {point}
        </span>
      ))}
    </div>
  );
}
