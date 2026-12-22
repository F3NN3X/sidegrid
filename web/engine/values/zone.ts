// The time somewhere else. A zone is named as in the IANA database, such as Europe/Oslo, and an empty one is that of this PC.
import type { Read, Scope } from "../scope";

type Time = [hours: number, minutes: number, seconds: number];
const zones = new Map<string, Intl.DateTimeFormat | null>();

/** The time of day there, or here. Undefined for a zone this browser doesn't know: the time here would be taken for the one there. */
export function timeIn(at: number, zone: string): Time | undefined {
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

/** The zone an element is about. An empty setting says here; a zone nobody knows yet is undefined, and not taken for the one here. */
export function zoneOf(zone: string | undefined, scope: Scope): Read<string | undefined> {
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
