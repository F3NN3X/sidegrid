// A moment or a day in words, wherever the studio says one: in the language and with the hours that the user chose under Units and time.
import { useMemo } from "react";
import type { WireUnits } from "../../formats/types.ts";
import { useAround } from "./around.ts";

const MOMENT: Intl.DateTimeFormatOptions = { dateStyle: "medium", timeStyle: "short" };

/** Until the server has said how the user wants it, it is as this browser has it. */
function made(units: WireUnits | undefined) {
  const of = (options: Intl.DateTimeFormatOptions) => {
    const how: Intl.DateTimeFormatOptions | undefined = units && {
      ...options,
      ...(options.timeStyle && { hourCycle: units.clock === "12" ? "h12" : "h23" }),
    };
    try {
      return new Intl.DateTimeFormat(units?.date, how ?? options);
    } catch {
      // Not a language this browser knows by that name.
      return new Intl.DateTimeFormat("en-GB", how ?? options);
    }
  };
  const all = {
    /** 27 Dec 2026 */
    day: of({ dateStyle: "medium" }),
    /** 27 December 2026 */
    wholeDay: of({ dateStyle: "long" }),
    /** 12:41 */
    time: of({ timeStyle: "short" }),
    /** 27 Dec 2026, 12:41 */
    moment: of(MOMENT),
    /** 27 Dec 2026, 12:41:07 */
    second: of({ ...MOMENT, timeStyle: "medium" }),
  };
  type How = keyof typeof all;
  /** Undefined: it is no time. */
  return (at: number | string | undefined, how: How = "moment"): string | undefined => {
    const date = new Date(at ?? Number.NaN);
    return Number.isNaN(date.getTime()) ? undefined : all[how].format(date);
  };
}

export type When = ReturnType<typeof made>;

export function useWhen(): When {
  const units = useAround()?.units;
  return useMemo(() => made(units), [units]);
}
