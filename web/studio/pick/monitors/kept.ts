import { useCallback, useState } from "react";
import type { WireMonitorsKept } from "../../../formats/types.ts";
import { useEvery } from "../../frame/every.ts";
import { ask, send, whyNot } from "../../server.ts";

export type Arrangement = WireMonitorsKept["kept"][number];

const EVERY = 3000;
const NOT = "Can't reach Sidegrid. Try again.";

/** The arrangements of the monitors that were remembered, and how they stand to what is there now. Undefined: nobody knows yet. */
export function useKeptMonitors() {
  const [now, setNow] = useState<WireMonitorsKept>();
  const read = useCallback(async () => {
    try {
      const answer = await ask("/api/monitors/kept");
      if (!answer.ok) return;
      const next = (await answer.json()) as WireMonitorsKept;
      setNow((before) => (JSON.stringify(before) === JSON.stringify(next) ? before : next));
    } catch {
      // It is asked for again soon.
    }
  }, []);
  useEvery(EVERY, read);
  return [now, read] as const;
}

/** Why it wasn't done. */
async function done(doing: Promise<Response>): Promise<string | undefined> {
  try {
    const answer = await doing;
    return answer.ok ? undefined : await whyNot(answer);
  } catch {
    return NOT;
  }
}

export const remember = (title: string) => done(send("POST", "/api/monitors/kept", { title }));
export const forget = (id: string) => done(ask(`/api/monitors/kept/${id}`, { method: "DELETE" }));
/** It comes back once somebody has said on a monitor whether it is to stay. */
export const putBack = (id: string) => done(ask(`/api/monitors/kept/${id}`, { method: "POST" }));

/** What is in it, in words. */
export const inWords = ({ monitors }: Arrangement) =>
  monitors.map(({ title, width, height }) => `${title || "Monitor"} ${width} × ${height}`).join(", ");
