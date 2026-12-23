// What the set-up of a touchscreen asks of the server and of the app.
import { useCallback, useState } from "react";
import type {
  Displays,
  WireShowsSetup,
  WireTouchSetup,
  WireTouchSetupNow,
  WireTouchscreens,
} from "../../../formats/types.ts";
import type { Doc } from "../../files/document.ts";
import { useEvery } from "../../frame/every.ts";
import { ask, send, whyNot } from "../../server.ts";

const EVERY = 1500;

/** The touchscreens there are now, and how those are that are read. Undefined: nobody knows yet. `why`: Windows doesn't say. */
export function useTouchscreens(): { now?: WireTouchscreens; why?: string } {
  const [said, setSaid] = useState<{ now?: WireTouchscreens; why?: string }>({});
  const read = useCallback(async () => {
    try {
      const answer = await ask("/api/touchscreens");
      const next = answer.ok ? { now: (await answer.json()) as WireTouchscreens } : { why: await whyNot(answer) };
      setSaid((before) => (JSON.stringify(before) === JSON.stringify(next) ? before : next));
    } catch {
      // It is asked for again soon.
    }
  }, []);
  useEvery(EVERY, read);
  return said;
}

const pathOf = (display: string) => `/api/displays/${display}/setup`;

/** This page of the studio, for the server: only one at a time sets up the touch of a display. */
const ME = Math.random().toString(36).slice(2) || "me";

/** Another page of the studio does it now. */
export class Elsewhere extends Error {}

/**
 * The display shows this for some seconds, and the touchscreen of `panel` is read for it, or none. Gives what was touched since. `takes`:
 * also when another page of the studio does it.
 */
export async function put(
  display: string,
  show: WireShowsSetup,
  panel?: WireTouchSetup["panel"],
  takes = false,
): Promise<WireTouchSetupNow> {
  const answer = await send("PUT", pathOf(display), { show, by: ME, takes, ...(panel && { panel }) });
  if (answer.status === 409) throw new Elsewhere(await whyNot(answer));
  if (!answer.ok) throw new Error(await whyNot(answer));
  return (await answer.json()) as WireTouchSetupNow;
}

/** Whatever became of it: the display is over with it by itself soon. */
export const end = (display: string) => ask(`${pathOf(display)}?by=${ME}`, { method: "DELETE" }).catch(() => {});

/** No display has the touchscreen at this place any more. Whether that is saved. */
export function takeOff(file: Doc<Displays>, port: string): Promise<boolean> {
  file.change((doc) => ({
    ...doc,
    displays: doc.displays.map((one) => (one.panel?.port === port ? { ...one, panel: undefined } : one)),
  }));
  return file.flush();
}
