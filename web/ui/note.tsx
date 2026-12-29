import type { ReactNode } from "react";
import { Icon, type IconName } from "./icon.tsx";
import styles from "./note.module.css";

type NoteProps = { kind?: "info" | "alert" | "status"; works?: boolean; children: ReactNode };

/** Something to know, where it is about. `alert`: it came just now or has to be seen, and is read out at once. `works`: it went well. */
export function Note({ kind = "info", works, children }: NoteProps) {
  const icon = kind === "alert" ? "alert" : "info";
  return (
    <div className={`${styles.note} ${styles[works ? "good" : kind]}`} role={kind === "info" ? undefined : kind}>
      <Icon name={works ? "check" : icon} />
      <div>{children}</div>
    </div>
  );
}

/** Where nothing is yet: what will be here, and what to do about it. */
export function Empty({ icon, title, children }: { icon: IconName; title: string; children?: ReactNode }) {
  return (
    <div className={styles.empty}>
      <span>
        <Icon name={icon} />
      </span>
      <h2>{title}</h2>
      {children}
    </div>
  );
}
