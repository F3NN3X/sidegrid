import type { Display, WireDisplay } from "../../formats/types.ts";
import { Choice } from "../../ui/choice.tsx";
import { Dot, type State } from "../../ui/dot.tsx";
import { Icon } from "../../ui/icon.tsx";
import { MenuButton, type MenuItem } from "../../ui/menu.tsx";
import type { Monitor } from "../pick/display/window.ts";
import type { How } from "../pick/touch/how.ts";
import { target } from "./carry.tsx";
import styles from "./display-row.module.css";

/** How it stands. A window needs no code, so it is never one that has to be let in. */
export function wordsOf(
  { paired, left, connections }: WireDisplay,
  isWindow: boolean,
  isTaken = false,
): [State, string] {
  if (!paired && isWindow) return ["none", "Window not open"];
  if (!paired) return ["none", left === undefined ? "Not paired" : "Pair again"];
  if (connections === 0 && isTaken) return ["warn", "Not open in Rust Panel"];
  return connections === 0 ? ["none", "Not connected"] : ["ok", "Connected"];
}

/** What brought a page that nobody chose. */
const BY = { rule: "by a rule", alert: "by an alert" };

/**
 * What is on it now, as far as that isn't what was chosen for it: the screen, and which of its pages. What brought the page stands before
 * it, where a long name doesn't hide it, and on a line of its own: it didn't bring the screen.
 */
function nowOn({ connections, screen, page, pages, by }: WireDisplay, chosen: string, titleOf: TitleOf): string[] {
  if (connections === 0) return [];
  const title = pages.length > 1 ? pages.find(({ id }) => id === page)?.title : undefined;
  const other = screen !== undefined && screen !== chosen ? titleOf(screen) : undefined;
  if (title && by) return [...(other ? [`Now: ${other}`] : []), `Now ${BY[by]}: ${title}`];
  const all = [other, title].filter(Boolean);
  return all.length > 0 ? [`Now: ${all.join(" · ")}`] : [];
}

/** Which monitor it is on, and how large that is. Of a page in a browser nobody is told its size. */
function placeOf({ title, kind, monitor }: Display, on: Monitor | undefined, isInRustPanel: boolean) {
  const name = kind === "window" ? monitor !== title && monitor : isInRustPanel && "Shown by Rust Panel";
  // The size stays on one line, also where the rest goes on below.
  const size = on && `${on.width}\u00a0×\u00a0${on.height}`;
  return [name, size].filter(Boolean).join(" · ");
}

/** So many letters have room in the smallest window. What is longer is said whole under the pointer, which is on the name all over the row. */
const FITS = 24;

type TitleOf = (screen: string) => string | undefined;

interface Props {
  display: WireDisplay;
  /** Its settings. */
  own: Display;
  /** The monitor it is on, when that is known. */
  monitor?: Monitor;
  /** Rust Panel took it over from a window of the app, and has it open no more. */
  isTaken: boolean;
  /** A panel of Rust Panel shows it. */
  isInRustPanel: boolean;
  /** The screen that was chosen for it. Empty: the default one. */
  chosen: string;
  screens: readonly { value: string; title: string }[];
  titleOf: TitleOf;
  /** It is what the details are about. */
  on: boolean;
  /** A screen is held over it. */
  isOver: boolean;
  /** How its touch is. Left out: it has no touchscreen that Sidegrid reads. */
  touch?: How;
  /** Its monitor shows Sidegrid twice, and this is one of the two. */
  isTwice: boolean;
  items: readonly MenuItem[];
  onChoose: () => void;
  onShow: (screen: string | undefined) => void;
  onTouch: () => void;
}

/** A display on one line: where it is, how it stands, and the screen that was chosen for it. A press anywhere else on it opens its settings. */
export function DisplayRow(props: Props) {
  const { display, own, chosen, screens, touch, onShow } = props;
  const { id, title } = display;
  const [state, words] = wordsOf(display, own.kind === "window", props.isTaken);
  const place = placeOf(own, props.monitor, props.isInRustPanel);
  const about = [...(place ? [place] : []), ...nowOn(display, chosen, props.titleOf)];
  const all = [title, ...about];
  return (
    <article
      className={styles.row}
      aria-label={title}
      data-on={props.on || undefined}
      data-over={props.isOver || undefined}
      {...target("display", id)}
    >
      <Icon name="monitor" />
      <div className={styles.what}>
        <button
          type="button"
          aria-label={`${title}, settings`}
          data-tip={all.some((one) => one.length > FITS) ? all.join(" · ") : undefined}
          onClick={props.onChoose}
        >
          {title}
        </button>
        {about.map((one) => (
          <small key={one}>{one}</small>
        ))}
        {props.isTwice && (
          <small className={styles.twice}>
            <Dot state="warn" />
            <span>Two displays on one monitor</span>
          </small>
        )}
        {touch?.short && (
          <button type="button" className={styles.touch} data-state={touch.state} onClick={props.onTouch}>
            <Dot state={touch.state} />
            <span>{touch.short}</span>
          </button>
        )}
      </div>
      <span className={styles.state} data-state={state}>
        <Dot state={state} />
        {words}
      </span>
      <Choice
        className={styles.screen}
        aria-label={`Screen on ${title}`}
        value={chosen}
        options={[{ value: "", title: "Default screen" }, ...screens]}
        onChange={(event) => onShow(event.target.value || undefined)}
      />
      <MenuButton
        kind="bare"
        icon="more"
        tip={`More options for ${title}`}
        label={`More options for ${title}`}
        items={props.items}
        className={styles.more}
      />
    </article>
  );
}
