import { createContext, type ReactNode, useContext } from "react";
import { createPortal } from "react-dom";
import { SearchButton } from "./search/finder.tsx";
import { Status } from "./status.tsx";
import { Line } from "./title-line.tsx";
import styles from "./top.module.css";

/** Where the section that is open puts its own part of the top line. */
export const TopPlace = createContext<HTMLElement | null>(null);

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
