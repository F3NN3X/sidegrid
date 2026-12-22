import type { ReactNode, Ref } from "react";
import type { Row } from "./rows.ts";
import styles from "./settings.module.css";

/** A row that isn't about one setting: its name, what is said of it, and then whatever it has. */
export const Part = ({ row, children }: { row: Row; children: ReactNode }) => (
  <div className={styles.part}>
    <h3>{row.title}</h3>
    {row.hint && <small>{row.hint}</small>}
    {children}
  </div>
);

/** Out of the app, to the user's browser. */
export const Link = ({ to, children }: { to: string; children: ReactNode }) => (
  <a href={to} target="_blank" rel="noreferrer">
    {children}
  </a>
);

interface TextProps {
  label: string;
  text: string;
  /** How high it is: `whole` as high as the text, `long` most of the window. */
  size?: "whole" | "long";
  own?: Ref<HTMLElement>;
}

/** Text to read and to copy, as it was written. */
export const Plain = ({ label, text, size, own }: TextProps) => (
  // biome-ignore lint/a11y/noNoninteractiveTabindex: it is scrolled with the keys.
  <section ref={own} className={`${styles.text} ${size ? styles[size] : ""}`} tabIndex={0} aria-label={label} data-copy>
    {text}
  </section>
);
