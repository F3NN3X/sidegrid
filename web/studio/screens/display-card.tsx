import type { Screen, WireDisplay } from "../../formats/types.ts";
import { Dot, type State } from "../../ui/dot.tsx";
import { Picture } from "../draw/picture.tsx";
import styles from "./cards.module.css";
import { target } from "./carry.tsx";

export function wordsOf({ paired, left, connections }: WireDisplay): [State, string] {
  if (!paired) return ["none", left === undefined ? "Not let in" : "Has to be let in again"];
  return connections === 0 ? ["none", "Not connected"] : ["ok", "Connected"];
}

interface Props {
  display: WireDisplay;
  /** The screen it shows now, when that can be read. */
  screen: Screen | undefined;
  /** It is what the details are about. */
  on: boolean;
  /** A screen is held over it. */
  isOver: boolean;
  onChoose: () => void;
}

/** A display with what it shows now. */
export function DisplayCard({ display, screen, on, isOver, onChoose }: Props) {
  const [state, words] = wordsOf(display);
  const page = display.pages.find(({ id }) => id === display.page);
  const isLive = display.connections > 0;
  return (
    <article
      className={styles.card}
      aria-label={display.title}
      data-on={on || undefined}
      data-over={isOver || undefined}
      {...target("display", display.id)}
    >
      <button
        type="button"
        className={styles.face}
        aria-label={`${display.title}, settings`}
        onClick={onChoose}
        data-away={isLive ? undefined : ""}
      >
        {screen && display.screen ? (
          <Picture className={styles.glass} name={display.screen} screen={screen} page={page?.id} isLive={isLive} />
        ) : (
          <span className={styles.glass}>Nothing to show</span>
        )}
      </button>
      <div className={styles.under}>
        <div className={styles.title}>
          <Dot state={state} />
          <b data-tip={display.title}>{display.title}</b>
        </div>
        <span className={styles.about}>
          {screen ? `${screen.title}${page ? ` · ${page.title}` : ""}` : "No screen"}
        </span>
        {!isLive && <span className={styles.about}>{words}</span>}
      </div>
    </article>
  );
}
