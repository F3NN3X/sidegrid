import { useEffect, useState } from "react";

const EVERY = 500;

/** Draws again twice a second, for what is as it is now. */
export function useTick() {
  const [, setTick] = useState(0);
  useEffect(() => {
    const timer = setInterval(() => setTick((tick) => tick + 1), EVERY);
    return () => clearInterval(timer);
  }, []);
}

/** How long ago something was read. */
export function ago(age: number | undefined): string {
  if (age === undefined) return "–";
  const seconds = Math.round(age / 1000);
  return seconds < 2 ? "now" : `${seconds} s ago`;
}
