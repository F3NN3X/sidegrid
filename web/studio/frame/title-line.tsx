import type { ReactNode } from "react";
import { version } from "../../../package.json";
import styles from "./top.module.css";
import { WindowButtons } from "./window-buttons.tsx";

/** The top line of any window: the mark, what is in it, and the window's buttons. In the app it is the title bar. */
export function Line({ children }: { children: ReactNode }) {
  return (
    <header className={styles.top} data-part-of-window>
      <svg className={styles.mark} viewBox="0 0 40 40" role="img" data-tip={`Sidegrid ${version}`}>
        <title>Sidegrid</title>
        <rect width="40" height="40" rx="10" fill="#ededf0" />
        <path
          d="M7 13V9Q7 7 9 7H14M26 7H31Q33 7 33 9V13M33 27V31Q33 33 31 33H26M14 33H9Q7 33 7 31V27"
          fill="none"
          stroke="#0c0c0e"
          strokeWidth="3"
          strokeLinecap="round"
        />
        <g fill="#0c0c0e">
          <rect x="12" y="13" width="7" height="14" rx="1.6" />
          <rect x="21" y="13" width="7" height="6" rx="1.6" />
          <rect x="21" y="21" width="7" height="6" rx="1.6" />
        </g>
      </svg>
      {children}
      <WindowButtons />
    </header>
  );
}
