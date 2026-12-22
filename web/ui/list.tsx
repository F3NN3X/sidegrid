import { Icon, type IconName } from "./icon.tsx";
import styles from "./list.module.css";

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
