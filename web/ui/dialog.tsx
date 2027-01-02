import { type ReactNode, type RefObject, useEffect, useId, useLayoutEffect, useRef } from "react";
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

const ALERT = '[role="alert"]';

/**
 * Why something was refused is brought into view, also when it lands under the fold: without it the button that was pressed looks dead. Only
 * after a press, so nothing jumps while somebody types, and only when it comes alone: what comes with more is read from its beginning.
 */
function useSeenAlerts(body: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const own = body.current;
    const dialog = own?.closest("dialog");
    if (!own || !dialog) return;
    let isAsked = false;
    const asked = () => {
      isAsked = true;
    };
    const typed = () => {
      isAsked = false;
    };
    const changes = new MutationObserver((all) => {
      if (!isAsked) return;
      const came = all.flatMap(({ type, addedNodes, target }) =>
        type === "characterData" ? [target] : [...addedNodes],
      );
      const alerts = came.map((node) => (node instanceof Element ? node : node.parentElement)?.closest(ALERT));
      const isOther = came.some((node, at) => node instanceof Element && node.isConnected && !alerts[at]);
      const alert = alerts.find((one) => one?.isConnected);
      if (isOther || !alert) return;
      alert.scrollIntoView({ block: "nearest" });
      isAsked = false;
    });
    changes.observe(own, { childList: true, characterData: true, subtree: true });
    dialog.addEventListener("click", asked, true);
    dialog.addEventListener("submit", asked, true);
    dialog.addEventListener("input", typed, true);
    return () => {
      changes.disconnect();
      dialog.removeEventListener("click", asked, true);
      dialog.removeEventListener("submit", asked, true);
      dialog.removeEventListener("input", typed, true);
    };
  }, [body]);
}

/** Something to decide or to fill in before anything else. It is open as long as it is there. A press beside it does nothing. */
export function Dialog({ title, isWide, help, foot, onClose, children }: Props) {
  const own = useRef<HTMLDialogElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const said = useId();
  useSeenAlerts(body);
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
