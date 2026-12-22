import { useSyncExternalStore } from "react";
import type { WireSourceState } from "../../../formats/types.ts";
import { theLive } from "../../live.ts";

/** Who reads the sensors of a PC. */
export const SENSORS = "sensor-api";

/** How each source is doing, by who reads it. */
export function useStates(): Readonly<Record<string, WireSourceState>> {
  const live = theLive();
  return useSyncExternalStore(live.onStates, live.sources);
}
