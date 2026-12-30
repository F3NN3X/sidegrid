// How each scene is going, as the server says it in a value, and running one from here.
import { useCallback } from "react";
import type { Look } from "../../../engine/values/readers.ts";
import type { WireError } from "../../../formats/types.ts";
import type { State } from "../../../ui/dot.tsx";
import { useFormAround, useRead } from "../../form/around.tsx";
import { BACK, RUN, SCENE, STOP } from "../../pick/action/steps.ts";
import { send } from "../../server.ts";

const COLORS: Record<string, State> = { running: "ok", done: "ok", partly: "warn", failed: "bad" };

export interface Stand {
  color: State;
  words: string;
  isRunning: boolean;
  /** Something of it can be put back. */
  canBack: boolean;
}

const UNKNOWN: Stand = { color: "none", words: "Contacting server…", isRunning: false, canBack: false };
/** The server lists those that are saved. */
const UNSAVED: Stand = { ...UNKNOWN, words: "Not saved yet" };

/** Gives how the scene with an id is going. */
export function useStands(): (id: string) => Stand {
  const { names } = useFormAround();
  const read = useCallback(
    (look: Look) => {
      const rows = names.get("scenes.list", look);
      if (!Array.isArray(rows)) return undefined;
      const all = rows as unknown as Record<string, string | boolean | null>[];
      return all.map(({ id, state, text, back }) => ({
        ...{ id: String(id), state: String(state), text: String(text ?? "") },
        back: back === true,
      }));
    },
    [names],
  );
  const one = (row: { id: string; state: string; text: string; back: boolean }): [string, Stand] => [
    row.id,
    {
      ...{ color: COLORS[row.state] ?? "none", words: row.text || "Ready" },
      ...{ isRunning: row.state === "running", canBack: row.back },
    },
  ];
  const all = useRead(read);
  const stands = new Map(all?.map(one));
  return (id) => stands.get(id) ?? (all ? UNSAVED : UNKNOWN);
}

/** It wasn't run: its steps are others than those that were confirmed. */
export const CHANGED = "changed";

async function ask(display: string | undefined, body: object): Promise<string | undefined> {
  const query = display === undefined ? "" : `?display=${encodeURIComponent(display)}`;
  try {
    const answer = await send("POST", `/api/do${query}`, body);
    if (answer.ok) return undefined;
    const { error } = (await answer.json()) as WireError;
    return error.code === CHANGED ? CHANGED : error.say;
  } catch {
    return "Server not responding. Check that Sidegrid is running.";
  }
}

/** Runs it for somebody who saw its steps, as they are in that version, and said yes to them. Gives why it came to nothing. */
export const run = (id: string, display: string | undefined, seen: string | undefined) =>
  ask(display, { do: RUN, with: { [SCENE]: id }, confirmed: true, seen });

/** Puts back what it changed. */
export const back = (id: string) => ask(undefined, { do: BACK, with: { [SCENE]: id } });

/** Ends it before its next step. */
export const stop = (id: string) => ask(undefined, { do: STOP, with: { [SCENE]: id } });
