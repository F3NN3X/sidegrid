// Another monitor in the place of one that is gone. Nothing tells the two from each other but time: one that is off for a moment comes back,
// and one that was there beside it all along isn't new. So this only leads to a question, and never to a change.
import { useCallback, useEffect, useRef, useState } from "react";
import type { Display, WireMonitors } from "../../../formats/types.ts";
import { useEvery } from "../../frame/every.ts";
import { addKept, keptList } from "../../frame/kept.ts";
import { type Monitor, monitorOf, whyNone } from "../../pick/display/window.ts";
import { ask } from "../../server.ts";

/** A display whose monitor isn't on, and the only monitor that can be there in its place. */
export interface Instead {
  own: Display;
  monitor: Monitor;
  /** It wasn't so any more when the user said yes. They are told until they close it, or can be asked again. */
  isOver?: true;
}

const EVERY = 3000;
/** For how long it has to be so, and how long nobody may have looked in between, in ms. */
const [LONG, GAP] = [60_000, 15_000];

const low = (text: string) => text.toLowerCase();
const nameOf = ({ path, monitor }: Display) => low(path || monitor || "");
/** This display's monitor, and that one. */
export const pairOf = ({ own, monitor }: Instead) => `${nameOf(own)}|${low(monitor.path)}`;

/** The pairs that were on at the same time, with those that the user said no to: neither is one in place of the other. */
export function together(displays: readonly Display[], monitors: readonly Monitor[]): string[] {
  const on = displays.filter((one) => one.kind === "window" && monitorOf(one, monitors));
  return on.flatMap((own) =>
    monitors.filter((one) => one.path && one !== monitorOf(own, monitors)).map((monitor) => pairOf({ own, monitor })),
  );
}

/** Those that a display can go to: they aren't the main one, and no display has them. */
function freeOf(displays: readonly Display[], monitors: readonly Monitor[]): Monitor[] {
  const held = displays.filter((one) => one.kind === "window").map((one) => monitorOf(one, monitors));
  return monitors.filter((one) => !one.main && !whyNone(one) && !held.includes(one));
}

/** Which displays could go to which monitor. Of several new monitors nobody knows which it is. */
export function insteadOf(
  displays: readonly Display[],
  monitors: readonly Monitor[],
  not: readonly string[],
): Instead[] {
  const windows = displays.filter((one) => one.kind === "window");
  const free = freeOf(displays, monitors);
  return windows
    .filter((own) => !monitorOf(own, monitors))
    .flatMap((own) => {
      const its = free.map((monitor) => ({ own, monitor })).filter((one) => !not.includes(pairOf(one)));
      return its.length === 1 ? its : [];
    });
}

/** Whether it is still so. What was asked about can be some seconds old, and another window can have done something meanwhile. */
export async function isStill({ own, monitor }: Instead, displays: readonly Display[]): Promise<boolean> {
  const answer = await ask("/api/monitors").catch(() => undefined);
  if (!answer?.ok) return false;
  const { monitors, remote } = (await answer.json()) as WireMonitors;
  const now = displays.find((one) => one.id === own.id && one.kind === "window" && nameOf(one) === nameOf(own));
  const isFree = freeOf(displays, monitors).some((one) => low(one.path) === low(monitor.path));
  return !remote && now !== undefined && !monitorOf(now, monitors) && isFree;
}

/** Since when each pair is so, as far as it was looked at, and when that was. */
export type Seen = ReadonlyMap<string, { since: number; last: number }>;
export const seenAt = (seen: Seen, pairs: readonly string[], now: number): Seen =>
  new Map(
    pairs.map((pair) => {
      const before = seen.get(pair);
      const isOn = before && now - before.last <= GAP;
      return [pair, { since: isOn ? before.since : now, last: now }];
    }),
  );
export const isLong = (seen: Seen, pair: string) => {
  const { since, last } = seen.get(pair) ?? { since: 0, last: 0 };
  return last - since >= LONG;
};

/** What the user is told goes only when the same display can be asked about again. */
export const withOver = (found: readonly Instead[], over: readonly Instead[]): Instead[] => [
  ...over.filter((one) => !found.some(({ own }) => own.id === one.own.id)),
  ...found,
];

const NOT = "monitors.not";
const add = (pairs: readonly string[]) => addKept(NOT, pairs);

/** It goes on while the user is elsewhere in the studio only when they are soon back. */
let seen: Seen = new Map();

/** Those that can be asked about now, what sends one away for good, and the monitors of this PC as far as they are known. Undefined displays: nobody is asked. */
export function useInstead(displays: readonly Display[] | undefined) {
  const [found, setFound] = useState<readonly Instead[]>([]);
  const [over, setOver] = useState<readonly Instead[]>([]);
  const [known, setKnown] = useState<readonly Monitor[]>([]);
  const last = useRef(displays);
  useEffect(() => {
    last.current = displays;
  }, [displays]);
  const isAsked = displays?.some((one) => one.kind === "window") === true;
  const read = useCallback(async () => {
    // What was known of them gets old from here on.
    if (!isAsked) return setKnown([]);
    const now = Date.now();
    try {
      const answer = await ask("/api/monitors");
      if (!answer.ok) return;
      const { monitors, remote, together: were = [] } = (await answer.json()) as WireMonitors;
      const all = last.current ?? [];
      // Those of another PC say nothing about the ones here.
      if (!remote) add(together(all, monitors));
      const here = remote ? [] : monitors;
      setKnown((before) => (JSON.stringify(before) === JSON.stringify(here) ? before : here));
      const pairs = remote
        ? []
        : insteadOf(all, monitors, [...keptList(NOT), ...were.flatMap(([a, b]) => [`${a}|${b}`, `${b}|${a}`])]);
      seen = seenAt(seen, pairs.map(pairOf), now);
      const next = pairs.filter((one) => isLong(seen, pairOf(one)));
      setOver((over) => (over.length > 0 ? withOver(next, over).filter((one) => one.isOver) : over));
      setFound((before) => (JSON.stringify(before) === JSON.stringify(next) ? before : next));
    } catch {
      // It is asked for again soon.
    }
  }, [isAsked]);
  useEvery(EVERY, read);
  const without = (one: Instead) => (all: readonly Instead[]) => all.filter((other) => pairOf(other) !== pairOf(one));
  const dismiss = (one: Instead) => {
    if (one.isOver) return setOver(without(one));
    add([pairOf(one)]);
    setFound(without(one));
  };
  const end = (one: Instead) => {
    // It has to be so for as long as the first time before it is asked again.
    seen = new Map([...seen].filter(([pair]) => pair !== pairOf(one)));
    setFound(without(one));
    setOver((all) => [...without(one)(all), { ...one, isOver: true }]);
  };
  // What was found is some seconds old, and the display can have gone elsewhere since.
  const isThere = ({ own }: Instead) =>
    displays?.some((one) => one.id === own.id && one.kind === "window" && nameOf(one) === nameOf(own));
  return { all: withOver(found, over).filter(isThere), monitors: known, dismiss, end };
}
