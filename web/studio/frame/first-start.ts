import { useEffect } from "react";
import { isEditor } from "../editor.ts";
import { ask, onServer } from "../server.ts";
import { address, go } from "./address.ts";

/** `instead`: this Sidegrid has its name and place, so one of them has to go for the other. */
export interface Earlier {
  title: string;
  folder: string;
  program: boolean;
  instead: boolean;
}

/** What the server knows of it (http/first_start.rs). */
export interface FirstStart {
  /** The data folder was empty, nobody has been through it, and there is no screen. */
  first: boolean;
  /** The Sidegrid 1.x that is on this PC, and whether its program still is. */
  earlier?: Earlier;
  /** Everything here was the preview's, and nobody has read that yet. Where it was, and whether the preview's program is still there. */
  came?: { from: string; program: boolean };
}

export async function readFirstStart(): Promise<FirstStart | undefined> {
  const answer = await ask("/api/first-start").catch(() => undefined);
  return answer?.ok ? ((await answer.json()) as FirstStart) : undefined;
}

/** From now on it only comes when somebody asks for it. While the server is away it is told when it is back. */
export function firstStartIsOver() {
  const stop = onServer(async () => {
    const answer = await ask("/api/first-start", { method: "DELETE" }).catch(() => undefined);
    if (answer?.ok) stop();
  });
}

/** Whoever opened the studio at a place wants that. */
const wasSent = location.hash.length > 1;

/** Goes there by itself when nobody has been through it. `usual` is where the studio opens: whoever is somewhere else by then stays. */
export function useFirstStart(usual: string) {
  useEffect(() => {
    if (wasSent || isEditor) return;
    let isAsked = false;
    return onServer(async () => {
      if (isAsked) return;
      isAsked = true;
      const known = await readFirstStart();
      // Without an answer it is asked again when the server is back.
      isAsked = known !== undefined;
      const { section, rest } = address();
      if ((known?.first || known?.came) && section === usual && rest.length === 0) go("first-run");
    });
  }, [usual]);
}
