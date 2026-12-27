import type { ReactNode, Ref } from "react";
import { Button } from "./button.tsx";
import styles from "./details.module.css";

interface Props {
  title: string;
  /** A few words under the title. */
  about?: ReactNode;
  /** What F1 opens while they are here: an article of Help. */
  help?: string;
  /** Where it goes back to: what this is a part of. */
  back?: { title: string; onBack: () => void };
  onClose?: () => void;
  children?: ReactNode;
}

/** What is said of one thing on the right: its head stays, and under it are groups with a line between them. */
export function Details({ title, about, help, back, onClose, children }: Props) {
  return (
    <>
      <header className={styles.head} data-help={help}>
        {back && <Button kind="bare" icon="left" data-back tip={`Back to ${back.title}`} onClick={back.onBack} />}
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
export function Group(given: { title?: string; help?: string; ref?: Ref<HTMLElement>; children: ReactNode }) {
  const { title, help, ref, children } = given;
  return (
    <section ref={ref} className={styles.group} aria-label={title} data-help={help}>
      {title && <h3>{title}</h3>}
      {children}
    </section>
  );
}
