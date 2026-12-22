import type { ReactNode } from "react";
import { Icon, type IconName } from "./icon.tsx";
import styles from "./note.module.css";

/** Something to know, where it is about. `alert`: it came just now or has to be seen, and is read out at once. */
export function Note({ kind = "info", children }: { kind?: "info" | "alert" | "status"; children: ReactNode }) {
  return (
    <div className={`${styles.note} ${styles[kind]}`} role={kind === "info" ? undefined : kind}>
      <Icon name={kind === "alert" ? "alert" : "info"} />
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
