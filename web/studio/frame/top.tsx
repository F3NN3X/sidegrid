import { createContext, type ReactNode, useContext } from "react";
import { createPortal } from "react-dom";
import { version } from "../../../package.json";
import { SearchButton } from "./search/finder.tsx";
import { Status } from "./status.tsx";
import styles from "./top.module.css";
import { WindowButtons } from "./window-buttons.tsx";

/** Where the section that is open puts its own part of the top line. */
export const TopPlace = createContext<HTMLElement | null>(null);

/** The top line of any window: the mark, what is in it, and the window's buttons. In the app it is the title bar. */
export function Line({ children }: { children: ReactNode }) {
  return (
    <header className={styles.top}>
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

/** The studio's: what the section puts there, and how it is. */
export function TopLine({ place }: { place: (element: HTMLElement | null) => void }) {
  return (
    <Line>
      <div className={styles.own} ref={place} />
      <SearchButton />
      <Status />
    </Line>
  );
}

/** Puts something into the top line, for a section that has more to say there than Top can. */
export function InTop({ children }: { children: ReactNode }) {
  const place = useContext(TopPlace);
  return place && createPortal(children, place);
}

/** A section's part of the top line: where you are, something short about it, and what can be done here. */
export function Top({ title, about, children }: { title: string; about?: string; children?: ReactNode }) {
  return (
    <InTop>
      <h1>{title}</h1>
      <span className={styles.about}>{about}</span>
      {children}
    </InTop>
  );
}
