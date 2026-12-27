// A monitor that shows Sidegrid twice: in a window of its own, and in Rust Panel, whose address is one of another display.
import { useCallback, useState } from "react";
import type { Display, WireShownTwice } from "../../../formats/types.ts";
import { useEvery } from "../../frame/every.ts";
import { addKept, keptList } from "../../frame/kept.ts";
import { ask } from "../../server.ts";

/** The display with the window, and the one that Rust Panel shows on the same monitor. */
export interface Twice {
  window: Display;
  page: Display;
}

const EVERY = 3000;
/** The pairs that are meant so. */
const MEANT = "monitors.twice";

/** The two, on this monitor: on another one it is asked about again. */
export const nameOf = ({ window, page }: Twice) => `${window.id}|${page.id}|${(window.path ?? "").toLowerCase()}`;

/** Those that are so now and aren't meant so, and what says that one is. Undefined displays: nobody is told. */
export function useTwice(displays: readonly Display[] | undefined) {
  const [found, setFound] = useState<WireShownTwice["twice"]>([]);
  const [meant, setMeant] = useState(() => keptList(MEANT));
  const has = (kind: Display["kind"]) => displays?.some((one) => one.kind === kind) === true;
  const isAsked = has("window") && has("page");
  const read = useCallback(async () => {
    if (!isAsked) return;
    try {
      const answer = await ask("/api/shown-twice");
      if (!answer.ok) return;
      const { twice } = (await answer.json()) as WireShownTwice;
      setFound((before) => (JSON.stringify(before) === JSON.stringify(twice) ? before : twice));
    } catch {
      // It is asked for again soon.
    }
  }, [isAsked]);
  useEvery(EVERY, read);
  // What was found is some seconds old, and a window can have gone from there since.
  const all = found.flatMap((one): Twice[] => {
    const window = displays?.find(({ id, kind }) => id === one.window && kind === "window");
    const page = displays?.find(({ id, kind }) => id === one.page && kind !== "window");
    return window && page && !meant.includes(nameOf({ window, page })) ? [{ window, page }] : [];
  });
  const dismiss = (one: Twice) => {
    addKept(MEANT, [nameOf(one)]);
    setMeant((before) => [...before, nameOf(one)]);
  };
  return { all, dismiss };
}
