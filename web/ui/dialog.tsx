import { type ReactNode, useId, useLayoutEffect, useRef } from "react";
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

/** So many letters are read out at once when it opens. More than that is something to go through. */
const SHORT = 500;

/** Something to decide or to fill in before anything else. It is open as long as it is there. A press beside it does nothing. */
export function Dialog({ title, isWide, help, foot, onClose, children }: Props) {
  const own = useRef<HTMLDialogElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const said = useId();
  useLayoutEffect(() => {
    const dialog = own.current;
    const before = document.activeElement;
    dialog?.showModal();
    // The browser would begin at the cross. A question begins at the answer that does nothing, and is read out with it.
    const field = dialog?.querySelector<HTMLElement>("input, select, textarea, [autofocus]");
    (field ?? dialog?.querySelector<HTMLElement>("footer > button:enabled"))?.focus();
    const words = body.current;
    if (!field && words && (words.textContent ?? "").length < SHORT) dialog?.setAttribute("aria-describedby", words.id);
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
      <div ref={body} id={said} className={styles.body}>
        {children}
      </div>
      {foot && <footer>{foot}</footer>}
    </dialog>
  );
}
