import type { Screen, WireDisplay } from "../../formats/types.ts";
import { Dot, type State } from "../../ui/dot.tsx";
import { Picture } from "../draw/picture.tsx";
import type { How } from "../pick/touch/how.ts";
import styles from "./cards.module.css";
import { target } from "./carry.tsx";

/** How it stands. A window needs no code, so it is never one that has to be let in. */
export function wordsOf(
  { paired, left, connections }: WireDisplay,
  isWindow: boolean,
  isTaken = false,
): [State, string] {
  if (!paired && isWindow) return ["none", "Window not open"];
  if (!paired) return ["none", left === undefined ? "Not let in" : "Has to be let in again"];
  if (connections === 0 && isTaken) return ["warn", "Not open in Rust Panel"];
  return connections === 0 ? ["none", "Not connected"] : ["ok", "Connected"];
}

interface Props {
  display: WireDisplay;
  /** It is a window of the app. */
  isWindow: boolean;
  /** Rust Panel took it over from a window of the app, and has it open no more. */
  isTaken: boolean;
  /** A panel of Rust Panel shows it. */
  isInRustPanel: boolean;
  /** The screen it shows now, when that can be read. */
  screen: Screen | undefined;
  /** It is what the details are about. */
  on: boolean;
  /** A screen is held over it. */
  isOver: boolean;
  /** How its touch is. Left out: it has no touchscreen that Sidegrid reads. */
  touch?: How;
  /** Its monitor shows Sidegrid twice, and this is one of the two. */
  isTwice: boolean;
  onChoose: () => void;
  onTouch: () => void;
}

/** A display with what it shows now. */
export function DisplayCard({
  display,
  isWindow,
  isTaken,
  isInRustPanel,
  screen,
  on,
  isOver,
  touch,
  isTwice,
  onChoose,
  onTouch,
}: Props) {
  const [state, words] = wordsOf(display, isWindow, isTaken);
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
        {isInRustPanel && <span className={styles.about}>Shown by Rust Panel</span>}
        {!isLive && <span className={styles.about}>{words}</span>}
        {isTwice && (
          <span className={styles.twice}>
            <Dot state="warn" />
            <span>Twice on one monitor</span>
          </span>
        )}
        {touch?.short && (
          <button type="button" className={styles.touch} data-state={touch.state} onClick={onTouch}>
            <Dot state={touch.state} />
            <span>{touch.short}</span>
          </button>
        )}
      </div>
    </article>
  );
}
