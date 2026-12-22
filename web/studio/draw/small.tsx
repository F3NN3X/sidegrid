import { type CSSProperties, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Screen, Widget } from "../../formats/types.ts";
import { Drawing } from "./drawing.tsx";
import { type AsDisplay, useDrawn } from "./drawn.ts";
import styles from "./small.module.css";
import { stillSourceOf } from "./source.ts";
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
}

/**
 * A small picture of a page, with the values of this moment and without effects. It is drawn when it is seen, one after the other: until its
 * turn its place is empty. Out of sight for long it is let go. It is never kept. What it is of is said beside it.
 */
export function Small({ name, screen, page, isLive, widgets }: Props) {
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
      {isMine && width > 0 && <Drawn {...{ name, screen, page, isLive, widgets }} />}
    </div>
  );
}

function Drawn({ name, screen, page, isLive, widgets }: Props) {
  const found = useDrawn(screen, PLAIN);
  const drawn = useMemo(() => {
    if (!found || !widgets) return found;
    return { ...found, own: { ...found.own, gone: [], widgets: { ...found.own.widgets, ...widgets } } };
  }, [found, widgets]);
  const source = useMemo(() => (isLive ? undefined : stillSourceOf(name)), [name, isLive]);
  return drawn && <Drawing name={name} drawn={drawn} page={page} source={source} />;
}
