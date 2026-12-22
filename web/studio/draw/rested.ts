import { useEffect, useState } from "react";
import { same } from "../files/parts.ts";

/** What is typed or pulled is drawn in small pictures once it has rested so long. */
const REST = 500;

/** As it was until it hasn't changed for a while. The same object as long as it says the same. */
export function useRested<T>(now: T): T {
  const [rested, setRested] = useState(now);
  const isSame = same(now, rested);
  useEffect(() => {
    if (isSame) return;
    const timer = setTimeout(() => setRested(now), REST);
    return () => clearTimeout(timer);
  }, [now, isSame]);
  return rested;
}
