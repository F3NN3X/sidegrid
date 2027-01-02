import type { ReactNode } from "react";
import { Icon, type IconName } from "../../ui/icon.tsx";
import styles from "./none.module.css";

/** In the place of a list with nothing in it yet: what will be there, and what brings it, unless that stands right over it. */
export function None({
  icon,
  title,
  by,
  children,
}: {
  icon: IconName;
  title: string;
  by?: ReactNode;
  children: string;
}) {
  return (
    <div className={styles.none}>
      <Icon name={icon} />
      <div>
        <b>{title}</b>
        <p>{children}</p>
      </div>
      {by}
    </div>
  );
}
