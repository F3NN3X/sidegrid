import type { Clock } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { common } from "../common";

type Time = [hours: number, minutes: number, seconds: number];
const zones = new Map<string, Intl.DateTimeFormat | null>();

/** The time of day there, or here. Undefined for a zone this browser doesn't know: the time here would be taken for the one there. */
function timeIn(at: number, zone: string): Time | undefined {
  const date = new Date(at);
  if (zone === "") return [date.getHours(), date.getMinutes(), date.getSeconds()];
  if (!zones.has(zone)) {
    const options = {
      timeZone: zone,
      hourCycle: "h23",
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
    } as const;
    try {
      zones.set(zone, new Intl.DateTimeFormat("en-GB", options));
    } catch {
      zones.set(zone, null);
    }
  }
  const parts = zones.get(zone)?.formatToParts(date);
  const part = (type: string) => Number(parts?.find((one) => one.type === type)?.value);
  return parts && [part("hour"), part("minute"), part("second")];
}

/** The zone it is about. An empty setting says here; a zone nobody knows yet is undefined, and not taken for the one here. */
function zoneOf(zone: string | undefined, scope: Scope): (look: Look) => string | undefined {
  if (zone === undefined) return () => "";
  const name = /^\{([^{}: ]+)\}$/.exec(zone)?.[1];
  if (name !== undefined) {
    const read = scope.raw(name);
    return (look) => {
      const { value } = read(look);
      return typeof value === "string" ? value : undefined;
    };
  }
  const read = scope.text(zone);
  return (look) => {
    const { text, known } = read(look);
    return known > 0 ? text : undefined;
  };
}

/** A clock face. The hands stand where the value says, and move only when it is another: once a second at most. */
export function ClockElement({ spec, scope }: { spec: Clock; scope: Scope }) {
  const start = (node: HTMLDivElement) => {
    const read = scope.raw(spec.clock);
    const zone = zoneOf(spec.zone, scope);
    const seconds = typeof spec.seconds === "string" ? scope.raw(spec.seconds) : undefined;
    const hands = [...node.querySelectorAll<SVGElement>(".hand")];
    return (look: Look) => {
      const { value, isOld } = read(look);
      const where = zone(look);
      const at = typeof value === "number" && Number.isFinite(value) ? value : undefined;
      const time = at === undefined || where === undefined ? undefined : timeIn(at, where);
      const [h, m, s] = time ?? [0, 0, 0];
      const isSecond = seconds ? Boolean(seconds(look).value) : spec.seconds === true;
      [(h % 12) * 30 + m / 2, m * 6 + s / 10, s * 6].forEach((turn, i) => {
        mark(hands[i], "data-gone", time && (i < 2 || isSecond) ? undefined : "");
        if (time) hands[i].style.setProperty("transform", `rotate(${turn}deg)`);
      });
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
