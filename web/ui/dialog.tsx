import { type ReactNode, useLayoutEffect, useRef } from "react";
import { Button } from "./button.tsx";
import styles from "./dialog.module.css";

interface Props {
  title: string;
  /** Something is beside what is chosen, such as a picture of it. */
  isWide?: boolean;
  /** What F1 opens while it is open: an article of Help. */
  help?: string;
  /** The buttons at its end, the main one last. */
  foot?: ReactNode;
  /** Escape or the cross was pressed. It goes when its owner takes it away, and not before. */
  onClose: () => void;
  children: ReactNode;
}

/** Something to decide or to fill in before anything else. It is open as long as it is there. A press beside it does nothing. */
export function Dialog({ title, isWide, help, foot, onClose, children }: Props) {
  const own = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const dialog = own.current;
    const before = document.activeElement;
    dialog?.showModal();
    // The browser would begin at the cross.
    dialog?.querySelector<HTMLElement>("input, select, textarea")?.focus();
    return () => {
      // Taken away while it is open, the browser gives the focus to nobody.
      dialog?.close();
      if (before instanceof HTMLElement && document.activeElement === document.body) before.focus();
    };
  }, []);
  return (
    <dialog
      ref={own}
      aria-label={title}
      data-help={help}
      className={isWide ? `${styles.dialog} ${styles.wide}` : styles.dialog}
      closedby="closerequest"
      onCancel={(event) => {
        // One of a file field in it comes by here too.
        if (event.target !== event.currentTarget) return;
        event.preventDefault();
        onClose();
      }}
      // The browser closes it at a second Escape, whatever was said to the first.
      onClose={() => own.current?.showModal()}
    >
      <header>
        <h2>{title}</h2>
        <Button kind="bare" icon="close" tip="Close" onClick={onClose} />
      </header>
      <div className={styles.body}>{children}</div>
      {foot && <footer>{foot}</footer>}
    </dialog>
  );
}
