import styles from "./icon.module.css";
import { ICONS } from "./icons.tsx";

export type IconName = keyof typeof ICONS;

/** One of the studio's own icons. What it means is said beside it, or in the name of the button it is in. */
export function Icon({ name }: { name: IconName }) {
  return (
    <svg className={styles.icon} viewBox="0 0 24 24" aria-hidden="true">
      {ICONS[name]}
    </svg>
  );
}
