import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { Button } from "../../../ui/button.tsx";
import styles from "./hold.module.css";

const LONG = 1200;

interface Props {
  onHeld: () => void;
  disabled?: boolean;
  /** What is said when it has to be pressed a second time. */
  again: string;
  children: ReactNode;
}

/**
 * A button that does it only after it was held: with a finger, the mouse, or Enter or the space bar. A screen reader can't hold, it only
 * clicks: then it asks once more, and the second click does it.
 */
export function Hold({ onHeld, disabled, again, children }: Props) {
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const [held, setHeld] = useState(false);
  const [asked, setAsked] = useState(false);
  const stop = useCallback(() => {
    clearTimeout(timer.current);
    setHeld(false);
  }, []);
  const start = () => {
    stop();
    setAsked(false);
    setHeld(true);
    timer.current = setTimeout(() => {
      setHeld(false);
      onHeld();
    }, LONG);
  };
  useEffect(() => stop, [stop]);
  const isKey = (key: string) => key === "Enter" || key === " ";
  const clicked = () => {
    setAsked(!asked);
    if (asked) onHeld();
  };
  return (
    <>
      <Button
        className={held ? `${styles.hold} ${styles.held}` : styles.hold}
        style={{ "--long": `${LONG}ms` } as React.CSSProperties}
        disabled={disabled}
        onPointerDown={(event) => event.button === 0 && start()}
        onPointerUp={stop}
        onPointerLeave={stop}
        onPointerCancel={stop}
        onKeyDown={(event) => {
          if (!isKey(event.key)) return;
          // Without this a short press is a click too.
          event.preventDefault();
          if (!event.repeat) start();
        }}
        onKeyUp={(event) => {
          if (isKey(event.key)) event.preventDefault();
          stop();
        }}
        // A finger and the mouse count their clicks. One that nobody counted has no pointer.
        onClick={(event) => event.detail === 0 && clicked()}
        onBlur={() => {
          stop();
          setAsked(false);
        }}
        onContextMenu={(event) => event.preventDefault()}
      >
        {children}
      </Button>
      <span role="status">{asked && again}</span>
    </>
  );
}
