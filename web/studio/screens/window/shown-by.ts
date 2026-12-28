// Which displays Rust Panel shows on this PC, and how one of them gets a window of Sidegrid's instead.
import { type RefObject, useCallback, useEffect, useRef, useState } from "react";
import type { WireShowHere, WireShownBy } from "../../../formats/types.ts";
import { look } from "../../frame/displays.ts";
import { useEvery } from "../../frame/every.ts";
import { ask, whyNot } from "../../server.ts";

export type Panel = WireShownBy["panels"][number];

/** What Rust Panel shows. */
export interface Seen {
  /** What it said last. Left out: it has said nothing yet. */
  panels?: readonly Panel[];
  /** It is there and doesn't answer now, so the panels can be others by now. */
  isSilent: boolean;
}

const EVERY = 3000;
const NOTHING: Seen = { isSilent: false };

/** The panels of Rust Panel that show a display of Sidegrid's. Nobody is asked while it isn't `isAsked`, and nothing is known then. */
export function usePanels(isAsked = true): Seen {
  const [seen, setSeen] = useState(NOTHING);
  const read = useCallback(async () => {
    if (!isAsked) return setSeen(NOTHING);
    try {
      const answer = await ask("/api/shown-by");
      if (!answer.ok) return;
      const { panels, silent = false } = (await answer.json()) as WireShownBy;
      setSeen((before) => {
        const now = { panels: silent ? before.panels : panels, isSilent: silent };
        return JSON.stringify(before) === JSON.stringify(now) ? before : now;
      });
    } catch {
      // It is asked for again soon.
    }
  }, [isAsked]);
  useEvery(EVERY, read);
  return isAsked ? seen : NOTHING;
}

/** The one that shows this display: of several, one that Sidegrid can take the place of. */
export function panelOf(display: string, { panels }: Seen): Panel | undefined {
  const own = panels?.filter((one) => one.display === display);
  return own?.find((one) => one.fills) ?? own?.[0];
}

/** Rust Panel said that it has no panel for this display. */
export const isClosed = (display: string, seen: Seen) =>
  !seen.isSilent && seen.panels !== undefined && !panelOf(display, seen);

/** Has a window of Sidegrid's take the place of a panel. The server asks Rust Panel first, and nothing is done when that doesn't answer. Why not, or nothing. */
export async function showHere(what: WireShowHere): Promise<string> {
  try {
    const answer = await ask("/api/shown-by/sidegrid", { method: "POST", body: JSON.stringify(what) });
    return answer.ok ? "" : await whyNot(answer);
  } catch {
    return "The server doesn't answer. Try it again.";
  }
}

/** A display that gets a window of Sidegrid's now, or didn't get it. */
export interface Going {
  display: string;
  /** The panel that shows it. Left out: Rust Panel took it, and has none for it now. */
  panel?: Panel;
  isBusy: boolean;
  /** Why it didn't work. */
  said: string;
}

export interface Takeover {
  now?: Going;
  take: (display: string, panel?: Panel) => void;
}

/**
 * Has a display get a window of Sidegrid's, and keeps how that goes: on the way the display is a window, and it can be a page again after
 * that, so what is said about it comes and goes. `shown` is the display that is looked at: why it didn't work is forgotten with it.
 */
export function useTakeover(shown: string | undefined): Takeover {
  const [now, setNow] = useState<Going>();
  const take = useCallback(async (display: string, panel?: Panel) => {
    setNow({ display, panel, isBusy: true, said: "" });
    const said = await showHere({ display, panel: panel?.panel });
    setNow(said ? { display, panel, isBusy: false, said } : undefined);
    void look();
  }, []);
  useEffect(
    () => () => setNow((before) => (before && !before.isBusy && before.display === shown ? undefined : before)),
    [shown],
  );
  return { now, take };
}

/** Gives a button the focus when that is on nothing else: then it is on the page, or on the pane that the button is in. */
export function focusBack(button: HTMLButtonElement | null) {
  const at = document.activeElement;
  if (button && (!at || (at !== button && at.contains(button)))) button.focus();
}

/** Gives a button the focus back that it lost while it was off. */
export function useFocusBack(button: RefObject<HTMLButtonElement | null>, isOff: boolean) {
  const wasOff = useRef(false);
  useEffect(() => {
    if (wasOff.current && !isOff) focusBack(button.current);
    wasOff.current = isOff;
  }, [button, isOff]);
}
