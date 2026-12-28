// Which displays Rust Panel shows on this PC, and how one of them gets a window of Sidegrid's instead.
import { useCallback, useState } from "react";
import type { WireShowHere, WireShownBy } from "../../../formats/types.ts";
import { useEvery } from "../../frame/every.ts";
import { ask, whyNot } from "../../server.ts";

export type Panel = WireShownBy["panels"][number];

const EVERY = 3000;

/** The panels of Rust Panel that show a display of Sidegrid's. Undefined: nobody knows yet. Nobody is asked while it isn't `isAsked`. */
export function usePanels(isAsked = true): readonly Panel[] | undefined {
  const [panels, setPanels] = useState<readonly Panel[]>();
  const read = useCallback(async () => {
    if (!isAsked) return;
    try {
      const answer = await ask("/api/shown-by");
      if (!answer.ok) return;
      const now = ((await answer.json()) as WireShownBy).panels;
      setPanels((before) => (JSON.stringify(before) === JSON.stringify(now) ? before : now));
    } catch {
      // It is asked for again soon.
    }
  }, [isAsked]);
  useEvery(EVERY, read);
  return panels;
}

/** The one that shows this display: of several, one that Sidegrid can take the place of. */
export function panelOf(display: string, panels: readonly Panel[] | undefined): Panel | undefined {
  const own = panels?.filter((one) => one.display === display);
  return own?.find((one) => one.fills) ?? own?.[0];
}

/** Has a window of Sidegrid's take the place of a panel. The server asks Rust Panel first, and nothing is done when that doesn't answer. Why not, or nothing. */
export async function showHere(what: WireShowHere): Promise<string> {
  try {
    const answer = await ask("/api/shown-by/sidegrid", { method: "POST", body: JSON.stringify(what) });
    return answer.ok ? "" : await whyNot(answer);
  } catch {
    return "The server doesn't answer. Try it again.";
  }
}
