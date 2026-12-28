// A display on this PC that needs no code: a window of the app on a monitor, or an address that is copied into another program.
import { useCallback, useState } from "react";
import type { Display, Displays, WireMonitors, WireNewKey } from "../../../formats/types.ts";
import type { Change, Doc } from "../../files/document.ts";
import { idFor } from "../../files/whole.ts";
import { useEvery } from "../../frame/every.ts";
import { ask, whyNot } from "../../server.ts";
import { PAGE } from "./let-in.tsx";

export type Monitor = WireMonitors["monitors"][number];

const EVERY = 3000;
export const NOT_SAVED = "The displays can't be saved now. What is in the way is said under Screens.";

/** The monitors that are on now. Undefined: nobody knows yet. */
export function useMonitorsNow(): readonly Monitor[] | undefined {
  const [monitors, setMonitors] = useState<readonly Monitor[]>();
  const read = useCallback(async () => {
    try {
      const answer = await ask("/api/monitors");
      if (!answer.ok) return;
      const now = ((await answer.json()) as WireMonitors).monitors;
      setMonitors((before) => (JSON.stringify(before) === JSON.stringify(now) ? before : now));
    } catch {
      // It is asked for again soon.
    }
  }, []);
  useEvery(EVERY, read);
  return monitors;
}

/** What it is called, with the number that `number_monitors` shows on it. */
export const nameOf = (monitor: Monitor, i: number) => `${i + 1}: ${monitor.title || "Monitor"}`;

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** The monitor a display is on, when it is on now. As the app has it (desktop/src/displays.rs). */
export function monitorOf({ monitor, path }: Display, all: readonly Monitor[]): Monitor | undefined {
  if (path) return all.find((one) => same(one.path, path));
  const named = monitor ? all.filter((one) => same(one.title, monitor)) : [];
  return named.length === 1 ? named[0] : undefined;
}

/** Whose window is on this monitor when several displays have it: one that has it by its path, and of those the first. As the app has it. */
export function holderOf(monitor: Monitor, displays: readonly Display[], all: readonly Monitor[]): Display | undefined {
  const own = displays.filter((one) => one.kind === "window" && monitorOf(one, all) === monitor);
  return own.find((one) => one.path) ?? own[0];
}

/** What makes a display a window on this monitor. The key it had goes: an address with it would go on. The app gets another one. */
export const windowOn = ({ title, path }: Monitor): Partial<Display> => ({
  kind: "window",
  monitor: title || "Monitor",
  path,
  key: undefined,
  taken: undefined,
});

/** What is said when the main monitor is chosen. */
export const ON_MAIN =
  "This is your main monitor. The window lies under the programs you open there, and over the desktop.";

/** Why no window can be on this monitor. */
export const whyNone = ({ path, shared }: Monitor) =>
  shared
    ? "Another monitor shows the same picture, and a window would cover both. In Windows, under Settings › System › Display, choose “Extend these displays”."
    : path
      ? undefined
      : "Windows doesn't say which monitor this is, so Sidegrid couldn't find it again. Another socket or cable can help.";

/**
 * Changes the displays. Why that isn't saved, or nothing. What the server refuses is taken back: all changes are in one file, so it would
 * hold up every later one. Anything else waits, and is saved when it can be.
 */
export async function changed(file: Doc<Displays>, change: Change<Displays>): Promise<string> {
  const made = file.change(change);
  if (await made.save()) return "";
  const { is, findings } = file.state();
  if (is !== "refused") return NOT_SAVED;
  made.takeBack();
  return `Nothing was changed, because it can't be saved${findings[0] ? `: ${findings[0].problem}` : ""}.`;
}

/** What a new display begins with: whoever has a second page finds the way to it. As the server has it for one that is let in by its code. */
const NEW: Partial<Display> = { kind: "page", dots: true };

/** Makes a display one that is on no monitor. Its other settings stay. */
const OFF: Partial<Display> = {
  kind: "page",
  monitor: undefined,
  path: undefined,
  key: undefined,
  panel: undefined,
  taken: undefined,
};

/** Adds a display, or changes one that is there. Those that `leaves` names leave their monitor to it. Its id once it is saved. Or why it isn't, and the id it gets when it can be. */
export async function save(
  file: Doc<Displays>,
  id: string | undefined,
  more: Partial<Display> & { title?: string },
  leaves: readonly string[] = [],
): Promise<{ id: string } | { why: string; waits: string }> {
  const all = file.state().doc?.displays ?? [];
  const title = more.title || "Display";
  const own = id ?? idFor(title, new Set(all.map((one) => one.id)), "display");
  const why = await changed(file, (doc) => {
    if (!id) return { ...doc, displays: [...doc.displays, { ...NEW, ...more, id: own, title } as Display] };
    if (!doc.displays.some((one) => one.id === id)) return undefined;
    return {
      ...doc,
      displays: doc.displays.map((one) =>
        one.id === id ? { ...one, ...more } : leaves.includes(one.id) ? { ...one, ...OFF } : one,
      ),
    };
  });
  return why ? { why, waits: own } : { id: own };
}

/** Another address for a display, with its key in it. The one before is over with that. */
export async function newAddress(id: string): Promise<{ address: string } | { why: string }> {
  try {
    const answer = await ask(`/api/displays/${id}/address`, { method: "POST" });
    if (!answer.ok) return { why: await whyNot(answer) };
    return { address: `${PAGE}#${((await answer.json()) as WireNewKey).key}` };
  } catch {
    return { why: "The server doesn't answer. Try it again." };
  }
}
