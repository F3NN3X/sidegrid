import { Dot, type State } from "../../ui/dot.tsx";
import { useDisplays } from "./displays.ts";
import styles from "./status.module.css";

function wordsOf(displays: ReturnType<typeof useDisplays>): [State, string] {
  if (displays === undefined) return ["none", "Connecting"];
  if (displays === "gone") return ["warn", "The server doesn't answer"];
  const live = displays.filter((display) => display.connections > 0).length;
  if (live === 0) return ["none", "No display is live"];
  return ["ok", live === 1 ? "Live on 1 display" : `Live on ${live} displays`];
}

/** How it is, at a glance. */
export function Status() {
  const [state, words] = wordsOf(useDisplays());
  return (
    <p className={styles.status}>
      <Dot state={state} />
      <span>{words}</span>
    </p>
  );
}
