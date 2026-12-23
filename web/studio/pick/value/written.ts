// What a value is now, as one text, wherever the studio lists values.
import { useCallback } from "react";
import { joined, UNKNOWN } from "../../../engine/values/format.ts";
import { type Info, manner, reading } from "../../../engine/values/reading.ts";
import type { WireUnits } from "../../../formats/types.ts";
import { useAround } from "../../draw/around.ts";

const SCALE = { ends: {}, around: { low: 0, high: 1 } };

/** With its unit, the way a card has it. Empty: there is nothing now. The time is asked for only by what is told by it. */
export function written(value: unknown, info: Info, units: WireUnits, clock: () => number): string {
  if (value === undefined || value === null || value === "") return "";
  if (Array.isArray(value)) {
    const [one, many] = info.type === "series" ? ["number", "numbers"] : ["line", "lines"];
    return `${value.length} ${value.length === 1 ? one : many}`;
  }
  if (info.type === "picture" || info.type === "video" || typeof value === "object") return "There";
  const { text, unit } = reading(value, manner(info), SCALE, units, info.type === "time" ? clock() : 0);
  return joined([text, unit]);
}

/** Until the user's own are there. */
const USUAL: WireUnits = { temperature: "C", wind: "m/s", clock: "24", showSeconds: false, date: "en-GB" };

/** The same for who has the value already. What isn't there has a sign. */
export function useWritten() {
  const units = useAround()?.units ?? USUAL;
  return useCallback((value: unknown, info: Info) => written(value, info, units, Date.now) || UNKNOWN, [units]);
}
