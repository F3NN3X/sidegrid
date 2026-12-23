// What the server says of the alerts, and what it is told of them. Whether one holds is only known there.
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import type { Alert, WireAlertPast, WireAlertsNow } from "../../../formats/types.ts";
import { theLive } from "../../live.ts";
import { ask, onServer, send, whyNot } from "../../server.ts";

type Now = WireAlertsNow | "gone" | undefined;

const EVERY = 2000;
const listeners = new Set<() => void>();
let now: Now;
let end: (() => void) | undefined;

function put(next: Now) {
  if (JSON.stringify(next) === JSON.stringify(now)) return;
  now = next;
  for (const call of listeners) call();
}

/** Looks now, for whoever just changed something. */
export async function look() {
  const answer = await ask("/api/alerts").catch(() => undefined);
  const said: WireAlertsNow | undefined = answer?.ok ? await answer.json().catch(() => undefined) : undefined;
  put(said ?? "gone");
}

function begin() {
  let isThere = false;
  const stop = onServer(() => {
    isThere = true;
    void look();
  });
  const timer = setInterval(() => isThere && !document.hidden && look(), EVERY);
  return () => {
    stop();
    clearInterval(timer);
  };
}

const listen = (call: () => void) => {
  listeners.add(call);
  end ??= begin();
  return () => {
    listeners.delete(call);
    if (listeners.size > 0) return;
    end?.();
    end = undefined;
  };
};

/** Undefined: nobody has said yet. `is`: how the file stands, as what was just saved is news too. */
export function useAlertsNow(is: string): Now {
  useEffect(() => {
    if (is === "saved") void look();
  }, [is]);
  return useSyncExternalStore(listen, () => now);
}

/** Why it wasn't done, in a sentence. */
async function tell(path: string, body: unknown): Promise<string | undefined> {
  try {
    const answer = await send("POST", path, body);
    void look();
    return answer.ok ? undefined : await whyNot(answer);
  } catch {
    return "The server doesn't answer.";
  }
}

export const saySeen = (id: string) => tell("/api/seen", { id });
export const showIt = (id: string) => tell(`/api/alerts/${encodeURIComponent(id)}/test`, {});
/** For so many minutes, until somebody says otherwise, or not any more. */
export const mute = (how: number | boolean) => tell("/api/control", { mute: how });

/** Milliseconds without another change until it is asked, and until it is asked again. */
const [REST, AGAIN] = [400, 5000];

/** How often this alert would have come, saved or not. Undefined: nobody has said yet, or can't. It isn't asked without an alert. */
export function usePast(alert: Alert | undefined): WireAlertPast | undefined {
  const [past, setPast] = useState<WireAlertPast>();
  const written = alert && JSON.stringify({ alert });
  const last = useRef(0);
  useEffect(() => {
    const own = ++last.current;
    if (written === undefined) return setPast(undefined);
    const look = async () => {
      const headers = { "content-type": "application/json" };
      const answer = await ask("/api/alerts/past", { method: "POST", headers, body: written }).catch(() => undefined);
      const said = answer?.ok ? await answer.json().catch(() => undefined) : undefined;
      if (own === last.current) setPast(said);
    };
    const first = setTimeout(look, REST);
    const timer = setInterval(() => !document.hidden && look(), AGAIN);
    return () => {
      last.current++;
      clearTimeout(first);
      clearInterval(timer);
    };
  }, [written]);
  return past;
}

/** Listens to these as long as they are looked at, so their sources read them also for an alert that is off or isn't saved. */
export function useListened(names: readonly string[]) {
  const all = names.join("\n");
  useEffect(() => {
    const ends = all ? all.split("\n").map((name) => theLive().listen(name, () => {})) : [];
    return () => {
      for (const end of ends) end();
    };
  }, [all]);
}
