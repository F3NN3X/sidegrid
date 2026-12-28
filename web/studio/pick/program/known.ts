// What the server says of the programs a key may start, and of what was started.
import { useEffect, useState } from "react";
import type { WireProgram, WirePrograms, WireStarts } from "../../../formats/types.ts";
import { whileSeen } from "../../frame/every.ts";
import { ask, onServer, send, whyNot } from "../../server.ts";

export const AWAY = "Server not responding. Check that Sidegrid is running.";

/** Why this file can't be started from a key. Undefined: it can. */
export async function lookAt(run: string): Promise<string | undefined> {
  try {
    const answer = await send("POST", "/api/starts/look", { run });
    return answer.ok ? undefined : await whyNot(answer);
  } catch {
    return AWAY;
  }
}

/** The programs the server has met, that a key can start as they are. */
export function useMet(): readonly WireProgram[] | undefined {
  const [all, setAll] = useState<readonly WireProgram[]>();
  useEffect(() => {
    let isOver = false;
    const read = async () => {
      const answer = await ask("/api/programs");
      const met = answer.ok ? ((await answer.json()) as WirePrograms).programs : [];
      if (!isOver) setAll(met.filter(({ run }) => /^[a-z]:\\.+\.exe$/i.test(run)));
    };
    read().catch(() => !isOver && setAll([]));
    return () => {
      isOver = true;
    };
  }, []);
  return all;
}

/** Milliseconds between two looks at what was started, while somebody looks at it. */
const EVERY = 3000;

/** What was started, and which can't be now. `isWatched`: asked again and again. */
export function useStarts(isWatched = false, when?: unknown): WireStarts | undefined {
  const [now, setNow] = useState<WireStarts>();
  // biome-ignore lint/correctness/useExhaustiveDependencies: it is asked again for each.
  useEffect(() => {
    let isOver = false;
    const read = async () => {
      const answer = await ask("/api/starts").catch(() => undefined);
      if (!answer?.ok) return;
      const told = (await answer.json()) as WireStarts;
      if (!isOver) setNow((before) => (JSON.stringify(before) === JSON.stringify(told) ? before : told));
    };
    const off = onServer(() => void read());
    const end = isWatched ? whileSeen(EVERY, read) : undefined;
    return () => {
      isOver = true;
      off();
      end?.();
    };
  }, [isWatched, when]);
  return now;
}
