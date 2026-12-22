import styles from "./dot.module.css";

/** How something is, in a colour. The words for it are always beside it. `none`: nobody knows, or it is off. */
export type State = "ok" | "warn" | "bad" | "none";

export const Dot = ({ state }: { state: State }) => (
  <i className={`${styles.dot} ${styles[state]}`} aria-hidden="true" />
);
