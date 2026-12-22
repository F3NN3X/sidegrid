import { useEffect, useLayoutEffect, useMemo, useRef } from "react";
import { EffectsOf, type Now } from "./effects";

/** The effects of a stage. Gives the ref of the node they are drawn in. */
export function useEffects(now: Now) {
  const slot = useRef<HTMLDivElement>(null);
  const effects = useMemo(() => new EffectsOf(), []);
  useLayoutEffect(() => effects.show(slot.current, now));
  useEffect(() => () => effects.close(), [effects]);
  return slot;
}
