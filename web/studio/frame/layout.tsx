import { createContext, type ReactNode, useContext, useLayoutEffect, useRef, useState } from "react";
import { useAddress } from "./address.ts";
import { Edge, useSide } from "./edge.tsx";
import styles from "./layout.module.css";
import { SECTIONS } from "./sections.ts";

/** Tells the frame whether a list is there, so the dock and the list are drawn as one. */
export const TellListed = createContext<(listed: boolean) => void>(() => {});

const LIST = { name: "list", usual: [192, 160], least: 144, most: 360 } as const;
/** One with things in each other, such as the parts of a widget, needs more. */
const TREE = { ...LIST, usual: [224, 176] } as const;
const DETAILS = { name: "details", usual: [320, 272], least: 272, most: 620 } as const;

interface Props {
  /** What the middle can be about: lines from ui/list.tsx. */
  list?: ReactNode;
  /** What stands over it. Left out: the name of the section. */
  listHead?: ReactNode;
  isTree?: boolean;
  /** More about one thing in the middle: ui/details.tsx. */
  details?: ReactNode;
  /** Which thing that is. For another one they begin at the top, and have the focus. */
  detailsOf?: string;
  /** The middle is a canvas: it fills the window, also behind the dock. What is chosen on it keeps the focus when the details come. */
  isCanvas?: boolean;
  children: ReactNode;
}

/** What every section is laid out with: a list on the left, what it is about in the middle, and details on the right. */
export function Layout({ list, listHead, isTree = false, details, detailsOf, isCanvas = false, children }: Props) {
  const left = useSide(isTree ? TREE : LIST);
  const tell = useContext(TellListed);
  const isListed = list !== undefined && left.open;
  useLayoutEffect(() => {
    tell(isListed);
    return () => tell(false);
  }, [tell, isListed]);
  useLayoutEffect(() => {
    if (!isCanvas) return;
    // A message then stands over what floats at the bottom.
    document.documentElement.dataset.canvas = "";
    return () => {
      delete document.documentElement.dataset.canvas;
    };
  }, [isCanvas]);
  const { section } = useAddress();
  const [isFolded, setFolded] = useState(false);
  return (
    <div
      className={isCanvas ? `${styles.layout} ${styles.canvas}` : styles.layout}
      data-alone={(details !== undefined && isFolded) || undefined}
    >
      {list !== undefined && (
        <div
          className={styles.list}
          data-side
          data-folded={!left.open || undefined}
          style={left.open ? { width: left.width } : undefined}
        >
          {left.open && (
            <nav className={styles.card} aria-label="What to show" data-part-of-window>
              <div className={styles.name}>
                {listHead || <span>{SECTIONS.find(({ id }) => id === section)?.title}</span>}
              </div>
              {list}
            </nav>
          )}
          <Edge side={left} at="left" label="Width of the list" />
        </div>
      )}
      <main className={styles.middle} tabIndex={-1}>
        {children}
      </main>
      {details !== undefined && (
        <Right key={detailsOf} takesFocus={!isCanvas} onFold={setFolded}>
          {details}
        </Right>
      )}
    </div>
  );
}

/**
 * Its own part, so details that come again are open, also when the ones before were folded away. They have the focus when they come, and
 * give it back when they go.
 */
function Right(props: { takesFocus: boolean; onFold: (is: boolean) => void; children: ReactNode }) {
  const { takesFocus, onFold, children } = props;
  const right = useSide(DETAILS);
  useLayoutEffect(() => onFold(!right.open), [onFold, right.open]);
  const card = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    if (!takesFocus) return;
    const own = card.current;
    const from = document.activeElement;
    own?.focus();
    return () => {
      const now = document.activeElement;
      // Whoever is somewhere else already stays there.
      if ((now === document.body || own?.contains(now)) && from instanceof HTMLElement) from.focus();
    };
  }, [takesFocus]);
  return (
    <div
      className={styles.details}
      data-side
      data-folded={!right.open || undefined}
      style={right.open ? { width: right.width } : undefined}
    >
      {/* Folded away it is still there, with what is typed in it. */}
      <aside ref={card} className={styles.card} aria-label="Details" tabIndex={-1} hidden={!right.open}>
        {children}
      </aside>
      <Edge side={right} at="right" label="Width of the details" />
    </div>
  );
}
