import { useEffect, useState } from "react";
import { whileSeen } from "../frame/every.ts";

const EVERY = 500;

/** Draws again twice a second while it is seen, for what is as it is now. */
export function useTick() {
  const [, setTick] = useState(0);
  useEffect(() => whileSeen(EVERY, () => setTick((tick) => tick + 1)), []);
}

/** How long ago something was read. */
export function ago(age: number | undefined): string {
  if (age === undefined) return "–";
  const seconds = Math.round(age / 1000);
  return seconds < 2 ? "now" : `${seconds} s ago`;
}
