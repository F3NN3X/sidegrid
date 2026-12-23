// How a touchscreen is that Sidegrid reads over USB, in words. A display's page and the studio say it alike.
import type { WirePanel } from "../../formats/types.ts";

type How = Pick<WirePanel, "why"> & { state?: WirePanel["state"] };

/** Undefined: it isn't known yet. */
export const howIs = ({ state, why }: How) =>
  state &&
  {
    connected: "Touchscreen connected",
    missing: "Touchscreen not found",
    elsewhere: "Another page has the touchscreen",
    wrong: why ?? "The touchscreen can't be read",
  }[state];
