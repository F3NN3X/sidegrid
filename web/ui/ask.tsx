import { type ReactNode, type RefObject, useEffect, useId, useRef } from "react";
import styles from "./ask.module.css";
import { Button, Buttons } from "./button.tsx";

interface Props {
  /** The button that was pressed for it. It may be away meanwhile. When nothing is done it has the focus again. */
  by: RefObject<HTMLElement | null>;
  /** What is done, on the button that does it. */
  yes: string;
  busy?: boolean;
  onYes: () => void;
  onNo: () => void;
  /** The question, and what else is to say or to choose about it. */
  children: ReactNode;
}

/** Asks before something goes for good, right where the button for it was pressed. */
export function Ask({ by, yes, busy, onYes, onNo, children }: Props) {
  const keep = useRef<HTMLButtonElement>(null);
  const said = useId();
  useEffect(() => {
    keep.current?.focus();
    return () => {
      if (document.activeElement === document.body) by.current?.focus();
    };
  }, [by]);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: whatever in it has the focus, Escape is a no.
    <div
      className={styles.ask}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || event.defaultPrevented) return;
        // It steps back this once: what is open round the question stays.
        event.preventDefault();
        event.stopPropagation();
        if (!busy) onNo();
      }}
    >
      <div id={said}>{children}</div>
      <Buttons>
        <Button ref={keep} aria-describedby={said} disabled={busy} onClick={onNo}>
          Keep
        </Button>
        <Button kind="bad" disabled={busy} onClick={onYes}>
          {yes}
        </Button>
      </Buttons>
    </div>
  );
}
