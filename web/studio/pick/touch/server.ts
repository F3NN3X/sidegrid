// What the set-up of a touchscreen asks of the server and of the app.
import { useCallback, useEffect, useRef, useState } from "react";
import type {
  Display,
  Displays,
  TouchPanel,
  WireShowsSetup,
  WireTouchSetup,
  WireTouchSetupNow,
  WireTouchscreens,
} from "../../../formats/types.ts";
import type { Doc } from "../../files/document.ts";
import { everySeen } from "../../frame/every.ts";
import { ask, send, whyNot } from "../../server.ts";
import { changed } from "../display/window.ts";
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

/**
 * Writes down the USB numbers of the touchscreens that were set up before a display knew them, while they are read and work. Without
 * them nobody could tell it from another one later.
 */
export function useNumbers(file: Doc<Displays> | undefined, displays?: readonly Display[], now?: WireTouchscreens) {
  /** Those it was tried for: once is enough. */
  const tried = useRef(new Set<string>());
  useEffect(() => {
    for (const { id, panel } of displays ?? []) {
      if (!file || !panel || panel.usb || tried.current.has(id)) continue;
      const its = now?.touchscreens.find((one) => one.ready && one.port === panel.port);
      const isRead = now?.displays.some((one) => one.id === id && one.state === "connected");
      if (!its?.usb || !isRead) continue;
      tried.current.add(id);
      void changed(file, (doc) => ({
        ...doc,
        displays: doc.displays.map((one) =>
          one.id === id && one.panel?.port === its.port && !one.panel.usb
            ? { ...one, panel: { ...one.panel, usb: its.usb } }
            : one,
        ),
      }));
    }
  }, [file, displays, now]);
}

const pathOf = (display: string) => `/api/displays/${display}/setup`;

/** This page of the studio, for the server: only one at a time sets up the touch of a display. */
const ME = Math.random().toString(36).slice(2) || "me";

/** Another page of the studio does it now. */
export class Elsewhere extends Error {}

/**
 * The display shows this for some seconds, and the touchscreen of `panel` is read for it, all of those at `ports` until one is
 * touched, or none. Gives what was touched since. `takes`: also when another page of the studio does it.
 */
export async function put(
  display: string,
  { panel, ports, ...show }: WireShowsSetup & Pick<WireTouchSetup, "panel" | "ports">,
  takes = false,
): Promise<WireTouchSetupNow> {
  const answer = await send("PUT", pathOf(display), { show, by: ME, takes, panel, ports });
  if (answer.status === 409) throw new Elsewhere(await whyNot(answer));
  if (!answer.ok) throw new Error(await whyNot(answer));
  return (await answer.json()) as WireTouchSetupNow;
}

/** Whatever became of it: the display is over with it by itself soon. */
export const end = (display: string) => ask(`${pathOf(display)}?by=${ME}`, { method: "DELETE" }).catch(() => {});

/**
 * A display has this touchscreen from now on. What another one had at that place goes: that isn't there any more, and only one can have a
 * place. `takes`: also when it is this one that the other display has. Why that isn't saved, or nothing.
 */
export function give(file: Doc<Displays>, id: string, panel: TouchPanel, takes: boolean): Promise<string> {
  return changed(file, (doc) => {
    if (!doc.displays.some((one) => one.id === id)) return undefined;
    const displays = doc.displays.map((one) => {
      if (one.id === id) return { ...one, panel };
      const { port, usb = "" } = panel;
      const isIts = isAt(one.panel, { port, usb, ready: true });
      return one.panel?.port === port && (takes || !isIts) ? { ...one, panel: undefined } : one;
    });
    return { ...doc, displays };
  });
}

/** What it costs another display that this one gets a place. */
export const goes = (title: string) =>
  `“${title}” used another touchscreen on that port. Its setup for that touchscreen will be removed.`;

/** No display has this touchscreen any more. Whether that is saved. */
export async function takeOff(file: Doc<Displays>, touchscreen: Touchscreen): Promise<boolean> {
  const why = await changed(file, (doc) => ({
    ...doc,
    displays: doc.displays.map((one) => (isAt(one.panel, touchscreen) ? { ...one, panel: undefined } : one)),
  }));
  return why === "";
}
