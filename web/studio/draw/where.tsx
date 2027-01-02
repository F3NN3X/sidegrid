import { type RefObject, useRef, useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Menu, type MenuItem } from "../../ui/menu.tsx";
import styles from "./line.module.css";

interface Props {
  title: string;
  /** A few words under it. */
  about?: string;
  /** The other screens and pages. */
  items: MenuItem[];
  /** Whether it has the focus when it comes. It is asked once. */
  takesFocus?: RefObject<boolean>;
}

/** Where the user is, in the top line. A press leads to another screen or page. */
export function At({ title, about, items, takesFocus }: Props) {
  const [by, setBy] = useState<Element>();
  /** Whether it was open when it was pressed: the press has closed it by then. */
  const was = useRef(false);
  return (
    <>
      <h1 className={styles.title}>
        <button
          ref={(button) => {
            if (!takesFocus) return;
            if (button && takesFocus.current) button.focus();
            takesFocus.current = false;
          }}
          type="button"
          className={styles.where}
          aria-haspopup="menu"
          aria-expanded={by !== undefined}
          data-tip="Another screen or page"
          onPointerDown={() => {
            was.current = by !== undefined;
          }}
          onClick={(event) => {
            if (!was.current) setBy(event.currentTarget);
            was.current = false;
          }}
        >
          <b>{title}</b>
          {about && <small>{about}</small>}
        </button>
      </h1>
      {by && <Menu label="Screens and pages" by={by} items={items} onClose={() => setBy(undefined)} />}
    </>
  );
}

/** Asks what becomes of work that a window that was closed didn't get saved. */
export function Old({ what, onTake, onDrop }: { what: string; onTake: () => void; onDrop: () => void }) {
  return (
    <div className={styles.old} role="alert">
      <span>Previous unsaved changes</span>
      <Button
        tip={`Restores your changes to this ${what} where nothing changed since. Press Ctrl+Z to undo`}
        onClick={onTake}
      >
        Restore
      </Button>
      <Button kind="bare" onClick={onDrop}>
        Discard
      </Button>
    </div>
  );
}
