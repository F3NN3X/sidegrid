import { type ComponentProps, type CSSProperties, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Screen, Widget, WireValue } from "../../formats/types.ts";
import { Drawing } from "./drawing.tsx";
import { type AsDisplay, type Tried, useDrawn } from "./drawn.ts";
import styles from "./small.module.css";
import { stillSourceOf, triedSourceOf } from "./source.ts";
import { wait } from "./turns.ts";

const PLAIN: AsDisplay = { effects: "none" };

interface Props {
  /** The screen's name, such as `mine/desk`. */
  name: string;
  /** What is drawn. For a widget or a theme it is a screen made up for it. The same object as long as nothing of it is another. */
  screen: Screen;
  /** The id of the page. Left out: the first one. */
  page?: string;
  /** Its values change as they come, as on a display that is on now. */
  isLive?: boolean;
  /** Widgets that are made up for it, by the names the screen has for them. The same object as long as they are the same. */
  widgets?: Readonly<Record<string, Widget>>;
  /**
   * What each value is: these are made up, as they usually are, so it says what is on it with nothing connected too. The same object as
   * long as they are the same. Left out: the values of now.
   */
  known?: readonly WireValue[];
  /** What isn't here and is drawn all the same, and below which address the server has it. The same object as long as it is the same. */
  tried?: Tried & { at: string };
  /** What lies over the page. The same object as long as it is the same. */
  says?: ComponentProps<typeof Drawing>["says"];
}

/**
 * A small picture of a page, with the values of this moment or made-up ones, and without effects. It is drawn when it is seen, one after the other: until its
 * turn its place is empty. Out of sight for long it is let go. It is never kept. What it is of is said beside it.
 */
export function Small({ name, screen, page, isLive, widgets, known, tried, says }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const [isMine, setMine] = useState(false);
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => {
    const node = box.current as HTMLDivElement;
    const observer = new ResizeObserver(() => setWidth(node.clientWidth));
    observer.observe(node);
    const leave = wait(node, setMine);
    return () => {
      observer.disconnect();
      leave();
    };
  }, []);
  const { size } = screen;
  return (
    <div
      ref={box}
      aria-hidden="true"
      className={styles.small}
      style={{ aspectRatio: `${size.width} / ${size.height}`, "--k": width / size.width } as CSSProperties}
    >
      {isMine && width > 0 && <Drawn {...{ name, screen, page, isLive, widgets, known, tried, says }} />}
    </div>
  );
}

type MadeUp = typeof import("./made-up.ts");
/** "none": they can't be loaded now, so it is drawn with the values of now. */
function useMadeUp(isWanted: boolean): MadeUp | "none" | undefined {
  const [madeUp, setMadeUp] = useState<MadeUp | "none">();
  useEffect(() => {
    if (!isWanted) return;
    let isOver = false;
    import("./made-up.ts").then(
      (found) => isOver || setMadeUp(found),
      () => isOver || setMadeUp("none"),
    );
    return () => {
      isOver = true;
    };
  }, [isWanted]);
  return isWanted ? madeUp : "none";
}

function Drawn({ name, screen, page, isLive, widgets, known, tried, says }: Props) {
  const found = useDrawn(screen, PLAIN, tried);
  const drawn = useMemo(() => {
    if (!found || !widgets) return found;
    return { ...found, own: { ...found.own, gone: [], widgets: { ...found.own.widgets, ...widgets } } };
  }, [found, widgets]);
  const madeUp = useMadeUp(known !== undefined);
  const source = useMemo(() => {
    if (isLive) return undefined;
    const still = tried ? triedSourceOf(name, tried.at, (theme) => tried.themes.has(theme)) : stillSourceOf(name);
    return known && madeUp && madeUp !== "none" ? madeUp.madeUp(still, known, "usual") : still;
  }, [name, isLive, known, madeUp, tried]);
  return drawn && madeUp && <Drawing name={name} drawn={drawn} page={page} source={source} says={says} />;
}
