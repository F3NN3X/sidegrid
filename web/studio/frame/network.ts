// Where the server listens, and where the user wants it. That is only here until a button does it: it is no setting to change by a slip.
import { useEffect, useSyncExternalStore } from "react";
import type { WireMove, WireNetwork } from "../../formats/types.ts";
import { moved } from "../moved.ts";
import { ask, onServer, send, whyNot } from "../server.ts";
import { settingsChanged } from "./app.ts";

interface State {
  /** Undefined until the server says. */
  now?: WireNetwork;
  chosen: Partial<WireMove>;
  isMoving?: boolean;
  /** Why it stayed where it was. */
  why?: string;
}

let state: State = { chosen: {} };
const listeners = new Set<() => void>();
const put = (more: Partial<State>) => {
  state = { ...state, ...more };
  for (const call of listeners) call();
};
const listen = (call: () => void) => {
  listeners.add(call);
  return () => listeners.delete(call);
};

/** Where it goes when the button is pressed: what is chosen here, or else what the file says already. */
export function wantedOf({ now, chosen }: State): WireMove | undefined {
  if (!now) return undefined;
  const { port, others } = { ...(now.next ?? now), ...chosen };
  return { port, others };
}

/** Whether that is somewhere else. */
export function isElsewhere(state: State): boolean {
  const { now } = state;
  const to = wantedOf(state);
  return now !== undefined && to !== undefined && (to.port !== now.port || to.others !== now.others);
}

export const choose = (chosen: Partial<WireMove>) => put({ chosen: { ...state.chosen, ...chosen }, why: undefined });
/** Whether the user chose something that isn't done yet. */
export const isChosen = () => !state.isMoving && Object.keys(state.chosen).length > 0 && isElsewhere(state);

/** Asks again, for whoever changed something about it. */
export async function read() {
  try {
    const answer = await ask("/api/network");
    if (answer.ok) put({ now: (await answer.json()) as WireNetwork });
  } catch {
    // The window says that the server doesn't answer.
  }
}

/** Where other devices find it. Undefined: they can't connect, or Windows doesn't say what it calls this PC. */
export function forOthers(now: WireNetwork | undefined): { http: string; https?: string } | undefined {
  if (!now?.others || !now.pc) return undefined;
  const pc = now.pc.toLowerCase();
  // The certificate isn't good for a name without a point.
  return { http: `http://${pc}:${now.port}`, ...(now.secure && { https: `https://${pc}.local:${now.port}` }) };
}

/** Has the server go there. When it can't, everything stays, and why is said. */
export async function move(to: WireMove) {
  put({ isMoving: true, why: undefined });
  try {
    const answer = await send("POST", "/api/network", to);
    if (!answer.ok) return put({ isMoving: false, why: await whyNot(answer) });
    const now = (await answer.json()) as WireNetwork;
    put({ now, chosen: {}, isMoving: false });
    // The server listens anew, and the app has a new token for every window.
    settingsChanged();
    // The live connection says it too, when there is one.
    moved({ to: now.port });
  } catch {
    put({ isMoving: false, why: "Server not responding. Nothing changed. Try again." });
  }
}

/** Nothing else than what is. The file says that too then. */
export function stay() {
  const { now } = state;
  put({ chosen: {}, why: undefined });
  if (now?.next) void move({ port: now.port, others: now.others });
}

/** `when`: it is asked again for each, such as when the settings are others. */
export function useNetwork(when?: unknown): State {
  // biome-ignore lint/correctness/useExhaustiveDependencies: it is asked again for each.
  useEffect(() => onServer(read), [when]);
  return useSyncExternalStore(listen, () => state);
}
