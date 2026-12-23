import type { ReactNode } from "react";
import { Button } from "./button.tsx";
import styles from "./details.module.css";

interface Props {
  title: string;
  /** A few words under the title. */
  about?: ReactNode;
  /** What F1 opens while they are here: an article of Help. */
  help?: string;
  onClose?: () => void;
  children?: ReactNode;
}

/** What is said of one thing on the right: its head stays, and under it are groups with a line between them. */
export function Details({ title, about, help, onClose, children }: Props) {
  return (
    <>
      <header className={styles.head} data-help={help}>
        <div>
          <h2>{title}</h2>
          {about && <small>{about}</small>}
        </div>
        {onClose && <Button kind="bare" icon="close" tip="Close" onClick={onClose} />}
      </header>
      {children}
    </>
  );
}

/** `help`: what F1 opens for who is in it, when that isn't the article of the whole. */
export function Group({ title, help, children }: { title?: string; help?: string; children: ReactNode }) {
  return (
    <section className={styles.group} aria-label={title} data-help={help}>
      {title && <h3>{title}</h3>}
      {children}
    </section>
  );
}
