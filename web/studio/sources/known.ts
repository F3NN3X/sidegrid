// What this section knows, asked for only while it is open: the list of the sources and the values, and what the user is connected to.
import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import type {
  WireConnection,
  WireConnectionKind,
  WireConnectionKinds,
  WireConnections,
  WireSourceState,
  WireUses,
  WireValueList,
} from "../../formats/types.ts";
import { useEvery } from "../frame/every.ts";
import { onAgain, theLive } from "../live.ts";
import { inOrder } from "../pick/value/found.ts";
import { ask, onServer } from "../server.ts";

/** Who reads the sensors of a PC. */
export const SENSORS = "sensor-api";

export interface Known {
  /** What is wrong with all of them. */
  note?: string;
  connections: WireConnection[];
  kinds: WireConnectionKind[];
}

const EVERY = 2000;

async function readConnected(): Promise<Known> {
  const [connections, kinds] = await Promise.all([ask("/api/connections"), ask("/api/connection-kinds")]);
  if (!connections.ok || !kinds.ok) throw new Error("not now");
  return { ...((await connections.json()) as WireConnections), ...((await kinds.json()) as WireConnectionKinds) };
}

/** What Sidegrid is connected to, and what can be. `isShown`: it is asked for again and again, and not only until it is known. */
export function useConnected(isShown: boolean) {
  const [known, setKnown] = useState<Known>();
  const isKnown = known !== undefined;
  const look = useCallback(async () => {
    try {
      setKnown(await readConnected());
    } catch {
      // It is asked for again soon.
    }
  }, []);
  const again = useCallback(() => (isShown || !isKnown) && look(), [isShown, isKnown, look]);
  useEvery(EVERY, again);
  return { known, look };
}

/** How each source is doing, by who reads it. */
export function useStates(): Readonly<Record<string, WireSourceState>> {
  const live = theLive();
  return useSyncExternalStore(live.onStates, live.sources);
}

/** Milliseconds in which more changes are waited for. */
const SOON = 300;
/** A source finds values while it runs, and nobody says so: while all of them are shown, the list is asked for again after so long. */
const SELDOM = 15_000;
/** What changes which values there are, or what they are called. */
const CHANGES = ["settings", "packages", "connections"];

/** Every source and every value there is. `isShown`: the values themselves are. */
export function useList(isShown: boolean): WireValueList | undefined {
  const [list, setList] = useState<WireValueList>();
  const [read] = useState(() => {
    let last = 0;
    return async () => {
      const mine = ++last;
      try {
        const answer = await ask("/api/values");
        if (!answer.ok) return;
        const all = (await answer.json()) as WireValueList;
        const next = { ...all, sources: inOrder(all.sources) };
        if (mine === last) setList((now) => (JSON.stringify(now) === JSON.stringify(next) ? now : next));
      } catch {
        // It is asked for again when the server is back.
      }
    };
  });
  useEffect(() => {
    const live = theLive();
    let timer: ReturnType<typeof setTimeout> | undefined;
    const soon = () => {
      clearTimeout(timer);
      timer = setTimeout(read, SOON);
    };
    let states = "";
    const ends = [
      onServer(read),
      onAgain(read),
      live.on("files", ({ files }) => files.some(({ kind }) => CHANGES.includes(kind)) && soon()),
      // One that answers now can have brought others.
      live.onStates(() => {
        const next = Object.entries(live.sources()).map(([id, { state }]) => `${id} ${state}`);
        if (next.join() === states) return;
        states = next.join();
        soon();
      }),
    ];
    return () => {
      clearTimeout(timer);
      for (const end of ends) end();
    };
  }, [read]);
  useEffect(() => {
    if (!isShown) return;
    const timer = setInterval(read, SELDOM);
    return () => clearInterval(timer);
  }, [isShown, read]);
  return list;
}

/** What uses something, as the server says it at this address. Undefined until it is there, and when nobody can say. */
export function useUses(path: string): WireUses | undefined {
  const [found, setFound] = useState<{ path: string; uses: WireUses }>();
  useEffect(() => {
    let isOver = false;
    const read = async () => {
      const answer = await ask(path);
      const uses = answer.ok ? ((await answer.json()) as WireUses) : undefined;
      if (!isOver && uses) setFound({ path, uses });
    };
    // Without it nothing is said of that.
    read().catch(() => {});
    return () => {
      isOver = true;
    };
  }, [path]);
  return found?.path === path ? found.uses : undefined;
}
