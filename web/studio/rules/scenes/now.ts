// How each scene is going, as the server says it in a value, and running one from here.
import { useCallback } from "react";
import type { Look } from "../../../engine/values/readers.ts";
import type { WireError } from "../../../formats/types.ts";
import type { State } from "../../../ui/dot.tsx";
import { useFormAround, useRead } from "../../form/around.tsx";
import { RUN, SCENE } from "../../pick/action/steps.ts";
import { send } from "../../server.ts";

const COLORS: Record<string, State> = { running: "ok", done: "ok", failed: "bad" };

export interface Stand {
  color: State;
  words: string;
  isRunning: boolean;
}

const UNKNOWN: Stand = { color: "none", words: "Contacting server…", isRunning: false };
/** The server lists those that are saved. */
const UNSAVED: Stand = { ...UNKNOWN, words: "Not saved yet" };

/** Gives how the scene with an id is going. */
export function useStands(): (id: string) => Stand {
  const { names } = useFormAround();
  const read = useCallback(
    (look: Look) => {
      const rows = names.get("scenes.list", look);
      if (!Array.isArray(rows)) return undefined;
      const all = rows as unknown as Record<string, string | null>[];
      return all.map(({ id, state, text }) => ({ id: String(id), state: String(state), text: text ?? "" }));
    },
    [names],
  );
  const one = ({ id, state, text }: { id: string; state: string; text: string }): [string, Stand] => [
    id,
    { color: COLORS[state] ?? "none", words: text || "Ready", isRunning: state === "running" },
  ];
  const all = useRead(read);
  const stands = new Map(all?.map(one));
  return (id) => stands.get(id) ?? (all ? UNSAVED : UNKNOWN);
}

/** What came of running it. `asks`: something in it has to be confirmed first. */
export type Ran = { why?: string; asks?: boolean };

export async function run(id: string, display: string | undefined, confirmed: boolean): Promise<Ran> {
  const query = display === undefined ? "" : `?display=${encodeURIComponent(display)}`;
  try {
    const answer = await send("POST", `/api/do${query}`, {
      ...{ do: RUN, with: { [SCENE]: id } },
      ...(confirmed && { confirmed }),
    });
    if (answer.ok) return {};
    if (answer.status === 428) return { asks: true };
    return { why: ((await answer.json()) as WireError).error.say };
  } catch {
    return { why: "Server not responding. Check that Sidegrid is running." };
  }
}
