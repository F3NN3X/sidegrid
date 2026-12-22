import { type ReactNode, useState } from "react";
import { Icon } from "../../ui/icon.tsx";
import { keep, kept } from "../frame/kept.ts";
import styles from "./fold.module.css";

interface Props {
  /** What this PC remembers it by: the next thing that has one like it opens it the same way. */
  id: string;
  title: string;
  /** How much in it was changed, seen while it is folded too. */
  changed?: number;
  children: ReactNode;
}

/** A group that is folded until somebody needs it. What is in it isn't there before that. */
export function Fold({ id, title, changed = 0, children }: Props) {
  const [isOpen, setOpen] = useState(() => kept(`fold.${id}`) === "open");
  return (
    <details
      className={styles.fold}
      open={isOpen}
      onToggle={(event) => {
        // One that is in it tells this one too.
        if (event.target !== event.currentTarget) return;
        const { open } = event.currentTarget;
        setOpen(open);
        keep(`fold.${id}`, open ? "open" : "");
      }}
    >
      <summary>
        <span>{title}</span>
        {changed > 0 && <small>{changed} changed</small>}
        <Icon name="down" />
      </summary>
      {isOpen && <div className={styles.inside}>{children}</div>}
    </details>
  );
}
