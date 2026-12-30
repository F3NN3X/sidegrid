import type { ReactNode } from "react";
import { Icon, type IconName } from "./icon.tsx";
import styles from "./list.module.css";

/** What stands over some of the lines of a section's list. */
export const Head = ({ children }: { children: ReactNode }) => <h2 className={styles.head}>{children}</h2>;

/** A line of a section's list: what the middle can be about. */
export function Entry(props: {
  icon?: IconName;
  title: string;
  /** How many there are of it, or another short word. */
  count?: number | string;
  /** It is the one that is shown. */
  on: boolean;
  onChoose: () => void;
}) {
  return (
    <button
      type="button"
      className={styles.entry}
      aria-current={props.on ? "page" : undefined}
      onClick={props.onChoose}
    >
      {props.icon && <Icon name={props.icon} />}
      <span>{props.title}</span>
      {props.count !== undefined && <small>{props.count}</small>}
    </button>
  );
}
