// Whether the connection has been lost long enough to say so: it often is back within a second, and nobody has to know.
import { useEffect, useState } from "react";
import type { LiveStatus } from "../engine/values/live.ts";

/** Milliseconds until it is said, and until Sidegrid is taken for not running. */
const [SAYS, GONE] = [3000, 30_000];

export interface Lost {
  /** When it was heard last, in milliseconds since 1970. */
  since: number;
  isGone: boolean;
}

export function useLost(status: LiveStatus): Lost | undefined {
  const [lost, setLost] = useState<Lost>();
  useEffect(() => {
    // Also while it tries for the first time: a page that is opened then says why there is nothing on it.
    if (status === "open") return setLost(undefined);
    const since = Date.now();
    const timers = [
      setTimeout(() => setLost({ since, isGone: false }), SAYS),
      setTimeout(() => setLost({ since, isGone: true }), GONE),
    ];
    return () => timers.forEach(clearTimeout);
  }, [status]);
  return lost;
}
