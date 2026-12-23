import type { Clock } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { timeIn, zoneOf } from "../../values/zone";
import { mark } from "../../write";
import { common } from "../common";

/** A clock face. The hands stand where the value says, and move only when it is another: once a second, or once a minute without a hand for the seconds. */
export function ClockElement({ spec, scope }: { spec: Clock; scope: Scope }) {
  const start = (node: HTMLDivElement) => {
    const read = scope.raw(spec.clock);
    const zone = zoneOf(spec.zone, scope);
    const seconds = typeof spec.showSeconds === "string" ? scope.raw(spec.showSeconds) : undefined;
    const hands = [...node.querySelectorAll<SVGElement>(".hand")];
    let stood = "";
    return (look: Look) => {
      const { value, isOld } = read(look);
      const where = zone(look);
      const at = typeof value === "number" && Number.isFinite(value) ? value : undefined;
      const time = at === undefined || where === undefined ? undefined : timeIn(at, where);
      const [h, m, s] = time ?? [0, 0, 0];
      const isSecond = seconds ? Boolean(seconds(look).value) : spec.showSeconds === true;
      const turns = [(h % 12) * 30 + m / 2, m * 6 + (isSecond ? s / 10 : 0), isSecond ? s * 6 : 0];
      const stands = time ? turns.join() : "";
      if (stands !== stood || stands === "") {
        stood = stands;
        turns.forEach((turn, i) => {
          mark(hands[i], "data-gone", time && (i < 2 || isSecond) ? undefined : "");
          if (time) hands[i].style.setProperty("transform", `rotate(${turn}deg)`);
        });
      }
      const words = time && `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}`;
      mark(node, "aria-label", words ?? "No time");
      mark(node, "data-none", time ? undefined : "");
      mark(node, "data-old", time && isOld ? "" : undefined);
    };
  };
  return (
    <div className="clock" role="img" {...common(spec)} ref={scope.write(start)}>
      <svg viewBox="0 0 100 100" aria-hidden="true">
        <circle className="face" cx="50" cy="50" r="48" />
        {Array.from({ length: 12 }, (_, i) => (
          <line
            // biome-ignore lint/suspicious/noArrayIndexKey: there are always twelve.
            key={i}
            className={i % 3 === 0 ? "tick main" : "tick"}
            x1="50"
            x2="50"
            y1="5"
            y2={i % 3 === 0 ? 12 : 9}
            transform={`rotate(${i * 30} 50 50)`}
          />
        ))}
        <line className="hand hour" x1="50" x2="50" y1="53" y2="27" />
        <line className="hand minute" x1="50" x2="50" y1="54" y2="14" />
        <line className="hand second" x1="50" x2="50" y1="60" y2="11" />
        <circle className="pin" cx="50" cy="50" r="2.8" />
      </svg>
    </div>
  );
}
