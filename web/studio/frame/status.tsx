import { useEffect, useRef, useState } from "react";
import { Dot, type State } from "../../ui/dot.tsx";
import { Pop } from "../../ui/pop.tsx";
import { isEditor } from "../editor.ts";
import { useDisplays } from "./displays.ts";
import { hear } from "./messages.tsx";
import styles from "./status.module.css";
import { StatusPanel } from "./status-panel.tsx";

function wordsOf(displays: ReturnType<typeof useDisplays>): [State, string] {
  if (displays === undefined) return ["none", "Connecting"];
  if (displays === "gone") return ["warn", "The server doesn't answer"];
  const live = displays.filter((display) => display.connections > 0).length;
  if (live === 0) return ["none", "No display is live"];
  return ["ok", live === 1 ? "Live on 1 display" : `Live on ${live} displays`];
}

/** How it is, at a glance. A press opens what acts on the displays right now. */
export function Status() {
  const displays = useDisplays();
  const [state, words] = wordsOf(displays);
  /** What was so last. At the start nothing has changed yet. */
  const last = useRef<string>(undefined);
  useEffect(() => {
    if (displays === undefined) return;
    if (last.current !== undefined && last.current !== words) hear(words);
    last.current = words;
  }, [displays, words]);
  const [by, setBy] = useState<Element>();
  /** Whether it was open when it was pressed: the press has closed it by then. */
  const was = useRef(false);
  // What it opens is done on the PC that runs Sidegrid.
  if (isEditor)
    return (
      <div className={styles.status}>
        <Dot state={state} />
        <span>{words}</span>
      </div>
    );
  return (
    <>
      <button
        type="button"
        className={styles.status}
        aria-haspopup="dialog"
        aria-expanded={by !== undefined}
        onPointerDown={() => {
          was.current = by !== undefined;
        }}
        onClick={(event) => {
          if (!was.current) setBy(event.currentTarget);
          was.current = false;
        }}
      >
        <Dot state={state} />
        <span>{words}</span>
      </button>
      {by && (
        <Pop by={by} onClose={() => setBy(undefined)} role="dialog" aria-label="Right now" className={styles.panel}>
          <StatusPanel displays={displays} />
        </Pop>
      )}
    </>
  );
}
