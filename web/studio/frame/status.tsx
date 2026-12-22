import { useCallback, useState } from "react";
import type { WireDisplays } from "../../formats/types.ts";
import { Dot, type State } from "../../ui/dot.tsx";
import { ask } from "../server.ts";
import { useEvery } from "./every.ts";
import styles from "./status.module.css";

const EVERY = 3000;

/** How many displays show something now. None: nobody knows yet. "gone": the server doesn't answer. */
function useLive(): number | "gone" | undefined {
  const [live, setLive] = useState<number | "gone">();
  const look = useCallback(async () => {
    try {
      const answer = await ask("/api/displays");
      if (!answer.ok) throw new Error(answer.statusText);
      const { displays } = (await answer.json()) as WireDisplays;
      setLive(displays.filter((display) => display.connections > 0).length);
    } catch {
      setLive("gone");
    }
  }, []);
  useEvery(EVERY, look);
  return live;
}

function wordsOf(live: number | "gone" | undefined): [State, string] {
  if (live === undefined) return ["none", "Connecting"];
  if (live === "gone") return ["warn", "The server doesn't answer"];
  if (live === 0) return ["none", "No display is live"];
  return ["ok", live === 1 ? "Live on 1 display" : `Live on ${live} displays`];
}

/** How it is, at a glance. */
export function Status() {
  const [state, words] = wordsOf(useLive());
  return (
    <p className={styles.status}>
      <Dot state={state} />
      <span>{words}</span>
    </p>
  );
}
