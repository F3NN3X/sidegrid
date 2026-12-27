// How a touchscreen is that Sidegrid reads over USB, in words. A display's page and the studio say it alike.
import type { WirePanel } from "../../formats/types.ts";

type How = Pick<WirePanel, "why" | "since"> & { state?: WirePanel["state"] };
/** A time in words. */
type Written = (since: number, isToday: boolean) => string | undefined;

function missing(since: number | undefined, written: Written | undefined): string {
  const isToday = since !== undefined && new Date(since).toDateString() === new Date().toDateString();
  const at = since === undefined ? undefined : written?.(since, isToday);
  return at ? `Touchscreen not found since ${at}. Look at its USB cable.` : "Touchscreen not found";
}

/** Undefined: it isn't known yet. With `written` it says too since when one is gone. */
export const howIs = ({ state, why, since }: How, written?: Written) =>
  state &&
  {
    connected: "Touchscreen connected",
    missing: missing(since, written),
    elsewhere: "Another page has the touchscreen",
    wrong: why ?? "The touchscreen can't be read",
    off: "Reading touchscreens over USB is off",
  }[state];
