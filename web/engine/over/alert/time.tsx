// How long an alert is there, and how long it stays. What stands still costs nothing: each changes only when it says something else.
import { useContext, useEffect, useLayoutEffect, useReducer, useRef } from "react";
import { Dark } from "../../seen";
import type { Clock } from "../../source";

const [MINUTE, HOUR, DAY] = [60_000, 3_600_000, 86_400_000];

/** An age in words, and the unit it goes by. */
function said(age: number): [string, number] {
  if (age < MINUTE) return ["just now", MINUTE];
  if (age < HOUR) return [`${Math.floor(age / MINUTE)} min ago`, MINUTE];
  if (age < DAY * 2) return [`${Math.floor(age / HOUR)} h ago`, HOUR];
  return [`${Math.floor(age / DAY)} days ago`, DAY];
}

export function Age({ since, clock }: { since: number; clock: Clock }) {
  const [turn, again] = useReducer((count: number) => count + 1, 0);
  // One that is made up to be looked at began at no time.
  const isKnown = since > 0;
  // biome-ignore lint/correctness/useExhaustiveDependencies: after each turn there is a next one.
  useEffect(() => {
    if (!isKnown) return;
    const age = Math.max(clock.now() - since, 0);
    const [, unit] = said(age);
    const timer = setTimeout(again, unit - (age % unit) + 20);
    return () => clearTimeout(timer);
  }, [isKnown, since, clock, turn]);
  return isKnown ? <span>{said(Math.max(clock.now() - since, 0))[0]}</span> : null;
}

/** In how many steps the time runs down at most. With a second for each it is fewer. */
const STEPS = 200;

/** The time that is left, as a line that gets shorter: one picture a second, where a movement would make all there are. */
export function Runs({ ends, all }: { ends: number; all: number }) {
  const node = useRef<HTMLElement>(null);
  const isDark = useContext(Dark);
  useLayoutEffect(() => {
    if (isDark) return;
    const whole = Math.max(all, 1);
    const pace = Math.max(whole / STEPS, 1000);
    let timer: ReturnType<typeof setTimeout> | undefined;
    const step = () => {
      const left = Math.max(ends - performance.now(), 0);
      node.current?.style.setProperty("scale", `${Math.min(left / whole, 1).toFixed(3)} 1`);
      if (left > 0) timer = setTimeout(step, Math.min(left, pace));
    };
    step();
    return () => clearTimeout(timer);
  }, [ends, all, isDark]);
  return (
    <span className="runs" aria-hidden="true">
      <i ref={node} />
    </span>
  );
}
