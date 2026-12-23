import { createContext, type ReactNode, useContext, useLayoutEffect, useRef } from "react";
import { Edge, useSide } from "./edge.tsx";
import styles from "./layout.module.css";

/** Tells the frame whether a list is there, so the dock and the list are drawn as one. */
export const TellListed = createContext<(listed: boolean) => void>(() => {});

const LIST = { name: "list", usual: 224, least: 170, most: 360 };
const DETAILS = { name: "details", usual: 340, least: 280, most: 620 };

interface Props {
  /** What the middle can be about: lines from ui/list.tsx. */
  list?: ReactNode;
  /** More about one thing in the middle: ui/details.tsx. */
  details?: ReactNode;
  /** Which thing that is. For another one they begin at the top, and have the focus. */
  detailsOf?: string;
  /** The middle is a canvas: it fills the window, also behind the dock. What is chosen on it keeps the focus when the details come. */
  isCanvas?: boolean;
  children: ReactNode;
}

/** What every section is laid out with: a list on the left, what it is about in the middle, and details on the right. */
export function Layout({ list, details, detailsOf, isCanvas = false, children }: Props) {
  const left = useSide(LIST);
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
  return (
    <div className={isCanvas ? `${styles.layout} ${styles.canvas}` : styles.layout}>
      {list !== undefined && (
        <div className={styles.list} data-side style={{ width: left.open ? left.width : 0 }}>
          {left.open && (
            <nav className={styles.card} aria-label="What to show" data-part-of-window>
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
        <Right key={detailsOf} takesFocus={!isCanvas}>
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
function Right({ takesFocus, children }: { takesFocus: boolean; children: ReactNode }) {
  const right = useSide(DETAILS);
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
    <div className={styles.details} data-side style={{ width: right.open ? right.width : 0 }}>
      {/* Folded away it is still there, with what is typed in it. */}
      <aside ref={card} className={styles.card} aria-label="Details" tabIndex={-1} hidden={!right.open}>
        {children}
      </aside>
      <Edge side={right} at="right" label="Width of the details" />
    </div>
  );
}
