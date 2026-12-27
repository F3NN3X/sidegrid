// What the set-up of a touchscreen asks of the server and of the app.
import { useCallback, useEffect, useState } from "react";
import type {
  Displays,
  TouchPanel,
  WireShowsSetup,
  WireTouchSetup,
  WireTouchSetupNow,
  WireTouchscreens,
} from "../../../formats/types.ts";
import type { Doc } from "../../files/document.ts";
import { everySeen } from "../../frame/every.ts";
import { NOT_SAVED } from "../../pick/display/window.ts";
import { ask, send, whyNot } from "../../server.ts";
import { isAt, type Touchscreen } from "./steps.ts";

/** The touchscreens there are now, and how those are that are read. Undefined: nobody knows yet. `why`: Windows doesn't say. */
export interface Touchscreens {
  now?: WireTouchscreens;
  why?: string;
}

/** Asked for again after so many ms. 0: nobody wants to know. */
export function useTouchscreens(every: number): Touchscreens {
  const [said, setSaid] = useState<Touchscreens>({});
  const read = useCallback(async () => {
    try {
      const answer = await ask("/api/touchscreens");
      const next = answer.ok ? { now: (await answer.json()) as WireTouchscreens } : { why: await whyNot(answer) };
      setSaid((before) => (JSON.stringify(before) === JSON.stringify(next) ? before : next));
    } catch {
      // It is asked for again soon.
    }
  }, []);
  useEffect(() => (every > 0 ? everySeen(every, read) : undefined), [every, read]);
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

/** A display has this touchscreen from now on. `takes`: no other one has it any more. Why that isn't saved, or nothing. */
export async function give(file: Doc<Displays>, id: string, panel: TouchPanel, takes: boolean): Promise<string> {
  file.change((doc) => {
    if (!doc.displays.some((one) => one.id === id)) return undefined;
    const displays = doc.displays.map((one) => {
      if (one.id === id) return { ...one, panel };
      const { port, usb = "" } = panel;
      return takes && isAt(one.panel, { port, usb, ready: true }) ? { ...one, panel: undefined } : one;
    });
    return { ...doc, displays };
  });
  return (await file.flush()) ? "" : NOT_SAVED;
}

/** No display has this touchscreen any more. Whether that is saved. */
export function takeOff(file: Doc<Displays>, touchscreen: Touchscreen): Promise<boolean> {
  file.change((doc) => ({
    ...doc,
    displays: doc.displays.map((one) => (isAt(one.panel, touchscreen) ? { ...one, panel: undefined } : one)),
  }));
  return file.flush();
}
