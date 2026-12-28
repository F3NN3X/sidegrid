// How one of the history ended, in words. Pure.
import type { WireAlertsNow } from "../../../formats/types.ts";

export type Past = WireAlertsNow["history"][number];

const WHY: Record<NonNullable<Past["why"]>, string> = {
  over: "Cleared automatically",
  expired: "Timed out",
  unknown: "Data unavailable",
  replaced: "Replaced or edited",
  quiet: "Muted while it was shown",
  off: "Switched off",
  removed: "The alert was deleted",
  stopped: "Sidegrid was stopped",
};

export function endedOf({ seen, started, ended, why, quiet }: Past, timeOf: (at: number) => string): string {
  if (seen !== undefined) return withQuiet(`Seen ${timeOf(seen)}`, quiet);
  // One that lasts no time came quietly, and is only here. A mute ends one that is shown, and that one was there for a while.
  if (why === "quiet") return ended === started ? "Silent alert" : WHY.quiet;
  if (why) return withQuiet(WHY[why], quiet);
  return withQuiet(ended === undefined ? "Still active" : "Ended", quiet);
}

/** The server doesn't say whether it was quiet from its beginning, or shown before or after that. */
const withQuiet = (how: string, quiet: boolean) => (quiet ? `${how} · Quiet for some or all of the time` : how);
